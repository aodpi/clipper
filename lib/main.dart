import 'dart:io';

import 'package:clipper/src/rust/api/notify.dart';
import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:window_manager/window_manager.dart';

import 'package:clipper/src/rust/api/recorder.dart';
import 'package:clipper/src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  await hotKeyManager.unregisterAll(); // clears leftovers after hot restart
  runApp(const ClipperApp());
}

class ClipperApp extends StatelessWidget {
  const ClipperApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Clipper',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(
          seedColor: const Color(0xFF2F6BFF),
          brightness: Brightness.dark,
        ),
        useMaterial3: true,
      ),
      home: const HomePage(),
    );
  }
}

class HomePage extends HookWidget {
  const HomePage({super.key});

  static const _bufferSeconds = 30;
  static const _fps = 60;

  @override
  Widget build(BuildContext context) {
    // State. useState returns the same ValueNotifier on every build, so
    // callbacks registered once (like the hotkey) always read current values.
    final encoder = useState<String?>(null);
    final buffering = useState(false);
    final saving = useState(false);
    final gameAudio = useState(true);
    final microphone = useState(false);
    final audioOffsetMs = useState(0.0);
    final clips = useState<List<String>>(const []);

    final ffmpegPath = useMemoized(
      () => p.join(File(Platform.resolvedExecutable).parent.path, 'ffmpeg.exe'),
    );
    final clipsDir = useMemoized(
      () => p.join(
        Platform.environment['USERPROFILE'] ?? Directory.current.path,
        'Videos',
        'Clipper',
      ),
    );
    final saveHotKey = useMemoized(
      () => HotKey(
        key: PhysicalKeyboardKey.f8,
        modifiers: [HotKeyModifier.alt],
        scope: HotKeyScope.system, // works while a game has focus
      ),
    );

    void show(String message) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(message)));
    }

    Future<void> start() async {
      final enc = encoder.value;
      if (enc == null) return;
      final tmp = await getTemporaryDirectory();
      try {
        await startBuffer(
          ffmpegPath: ffmpegPath,
          bufferDir: p.join(tmp.path, 'clipper_buffer'),
          seconds: _bufferSeconds,
          fps: _fps,
          encoder: enc,
        );
        if (context.mounted) buffering.value = true;
      } catch (e) {
        show('Couldn’t start the replay buffer: $e');
      }
    }

    Future<void> stop() async {
      await stopBuffer();
      if (context.mounted) buffering.value = false;
    }

    Future<void> saveLatestClip() async {
      if (!buffering.value || saving.value) return;
      saving.value = true;
      try {
        final path = await saveClip(outputDir: clipsDir);
        if (!context.mounted) return;
        clips.value = [path, ...clips.value];
        show('Clip saved');
        showToast(title: 'Clip Saved', subtitle: 'Saved', isError: false);
      } catch (e) {
        show('Couldn’t save the clip: $e');
      } finally {
        if (context.mounted) saving.value = false;
      }
    }

    /// Audio sources are chosen when the buffer starts, so restart it.
    Future<void> setAudio({bool? game, bool? mic}) async {
      gameAudio.value = game ?? gameAudio.value;
      microphone.value = mic ?? microphone.value;
      if (buffering.value) {
        await stop();
        await start();
      }
    }

    // Runs once on mount; the returned function runs on unmount.
    useEffect(() {
      // Stop ffmpeg and audio capture before the window closes. The close
      // waits for this listener, so the cleanup finishes first.
      WindowManager.instance.getCurrent()?.addListener((event) async {
        if (event is WindowCloseRequestedEvent) {
          await stopBuffer();
          await hotKeyManager.unregisterAll();
        }
      });

      Future<void> init() async {
        await hotKeyManager.register(
          saveHotKey,
          keyDownHandler: (_) => saveLatestClip(),
        );
        if (!File(ffmpegPath).existsSync()) {
          show('ffmpeg.exe is missing. Put it in windows/ffmpeg/ and rebuild.');
          return;
        }
        final detected = await detectEncoder(ffmpegPath: ffmpegPath);
        if (!context.mounted) return;
        encoder.value = detected;
        await start();
      }

      init();
      return () {
        hotKeyManager.unregister(saveHotKey);
      };
    }, const []);

    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    return Scaffold(
      appBar: AppBar(title: const Text('Clipper')),
      body: Padding(
        padding: const EdgeInsets.all(24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Card(
              child: SwitchListTile(
                value: buffering.value,
                onChanged: encoder.value == null
                    ? null
                    : (on) => on ? start() : stop(),
                secondary: Icon(
                  Icons.fiber_manual_record,
                  color: buffering.value ? Colors.redAccent : scheme.outline,
                ),
                title: Text(
                  buffering.value
                      ? 'Recording the last $_bufferSeconds seconds'
                      : 'Replay buffer is off',
                ),
                subtitle: Text(
                  'Encoder: ${encoder.value ?? 'checking…'}\n'
                  'Press Alt+F8 in game to save a clip',
                ),
                isThreeLine: true,
              ),
            ),
            const SizedBox(height: 16),
            FilledButton.icon(
              onPressed: buffering.value && !saving.value
                  ? saveLatestClip
                  : null,
              icon: saving.value
                  ? const SizedBox.square(
                      dimension: 18,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.content_cut),
              label: Text(
                saving.value ? 'Saving…' : 'Save last $_bufferSeconds seconds',
              ),
            ),
            const SizedBox(height: 16),
            Card(
              child: Column(
                children: [
                  SwitchListTile(
                    value: gameAudio.value,
                    onChanged: (v) => setAudio(game: v),
                    secondary: const Icon(Icons.volume_up_outlined),
                    title: const Text('Game audio'),
                    subtitle: const Text('Everything playing on your PC'),
                  ),
                  SwitchListTile(
                    value: microphone.value,
                    onChanged: (v) => setAudio(mic: v),
                    secondary: const Icon(Icons.mic_none),
                    title: const Text('Microphone'),
                    subtitle: const Text('Your default Windows mic'),
                  ),
                  ListTile(
                    leading: const Icon(Icons.sync),
                    title: Text(
                      'Audio sync: ${audioOffsetMs.value.round()} ms',
                    ),
                    subtitle: Slider(
                      value: audioOffsetMs.value,
                      min: -200,
                      max: 300,
                      divisions: 50,
                      onChanged: (v) => audioOffsetMs.value = v,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(height: 32),
            Text('Clips', style: theme.textTheme.titleMedium),
            const SizedBox(height: 8),
            Expanded(
              child: clips.value.isEmpty
                  ? Center(
                      child: Text(
                        'Saved clips show up here. They’re stored in\n$clipsDir',
                        textAlign: TextAlign.center,
                        style: TextStyle(color: scheme.onSurfaceVariant),
                      ),
                    )
                  : ListView.builder(
                      itemCount: clips.value.length,
                      itemBuilder: (context, i) {
                        final clip = clips.value[i];
                        return ListTile(
                          leading: const Icon(Icons.movie_outlined),
                          title: Text(p.basename(clip)),
                          subtitle: const Text('Show in folder'),
                          onTap: () =>
                              Process.run('explorer.exe', ['/select,', clip]),
                        );
                      },
                    ),
            ),
          ],
        ),
      ),
    );
  }
}
