import 'dart:io';

import 'package:auto_route/annotations.dart';
import 'package:clipper/src/models/models.dart';
import 'package:clipper/src/providers/app_init_controller.dart';
import 'package:clipper/src/rust/api/notify.dart';
import 'package:clipper/src/rust/api/recorder.dart';
import 'package:clipper/src/rust/api/thumbnail.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:hooks_riverpod/hooks_riverpod.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';

@RoutePage()
class HomePage extends HookConsumerWidget {
  const HomePage({super.key});

  static const _bufferSeconds = 30;
  static const _fps = 60;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final encoder = useState<String?>(null);
    final buffering = useState(true);
    final saving = useState(false);
    final clips = useState<List<GameClip>>(const []);

    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    final controller = ref.watch(appInitControllerProvider);

    final ffmpegPath = controller.requireValue.ffmpegPath;

    void show(String message) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(message)));
    }

    Future<void> stop() async {
      await stopBuffer();
      if (context.mounted) buffering.value = false;
    }

    Future<void> start() async {
      final enc = encoder.value;
      if (enc == null) {
        return;
      }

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
        show('Couldn\'t start the replay buffer: $e');
      }
    }

    Future<void> saveLatestClip() async {
      if (!buffering.value || saving.value) return;
      saving.value = true;
      try {
        final path = await saveClip(
          outputDir: controller.requireValue.clipsDir,
        );

        final thumbPath = await createThumbnail(
          ffmpegPath: controller.requireValue.ffmpegPath,
          clipPath: path,
          thumbPath: p.join(
            controller.requireValue.clipsDir,
            'thumbnails',
            '${p.basenameWithoutExtension(path)}.jpeg',
          ),
        );

        if (!context.mounted) {
          return;
        }

        clips.value = [
          GameClip(path: path, thumbPath: thumbPath),
          ...clips.value,
        ];
        showToast(title: 'Clipper', subtitle: 'Clip Saved', isError: false);
      } catch (e) {
        show('Couldn\'t save the clip: $e');
      } finally {
        if (context.mounted) saving.value = false;
      }
    }

    useEffect(() {
      Future<void> init() async {
        await hotKeyManager.register(
          controller.requireValue.saveHotKey,
          keyDownHandler: (_) => saveLatestClip(),
        );
        encoder.value = controller.requireValue.encoder;
      }

      init();

      return () async {
        await stopBuffer();
        hotKeyManager.unregister(controller.requireValue.saveHotKey);
      };
    }, const []);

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
                    : (v) => v ? start() : stop(),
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
            Text('Clips', style: theme.textTheme.titleMedium),
            const SizedBox(height: 8),
            Expanded(
              child: clips.value.isEmpty
                  ? Center(
                      child: Text(
                        'Saved clips show up here. They’re stored in\n${controller.requireValue.clipsDir}',
                        textAlign: TextAlign.center,
                        style: TextStyle(color: scheme.onSurfaceVariant),
                      ),
                    )
                  : ListView.builder(
                      itemCount: clips.value.length,
                      itemBuilder: (context, i) {
                        final clip = clips.value[i];
                        return ListTile(
                          leading: Image.file(File(clip.thumbPath)),
                          title: Text(p.basename(clip.path)),
                          subtitle: const Text('Show in folder'),
                          onTap: () => Process.run('explorer.exe', [
                            '/select,',
                            clip.path,
                          ]),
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
