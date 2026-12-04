import 'dart:io';

import 'package:auto_route/auto_route.dart';
import 'package:clipper/src/core/app_router.dart';
import 'package:clipper/src/models/models.dart';
import 'package:clipper/src/providers/app_init_controller.dart';
import 'package:clipper/src/providers/clips_controller.dart';
import 'package:clipper/src/providers/settings_controller.dart';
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

  static const _fps = 60;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final encoder = useState<String?>(null);
    final buffering = useState(isBuffering());
    final saving = useState(false);
    final clips = ref.watch(clipsControllerProvider);
    final settings = ref.watch(settingsControllerProvider).requireValue;
    final bufferLabel = describeSeconds(settings.bufferSeconds);
    // Buffer restarts run one after another, so quick setting changes
    // can't start two recorders at once.
    final restartQueue = useRef<Future<void>>(Future.value());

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
      if (context.mounted) {
        buffering.value = isBuffering();
      }
    }

    Future<void> start() async {
      final enc = encoder.value;

      if (enc == null) {
        return;
      }

      final tmp = await getTemporaryDirectory();
      final current = ref.read(settingsControllerProvider).requireValue;
      try {
        await startBuffer(
          ffmpegPath: ffmpegPath,
          bufferDir: p.join(tmp.path, 'clipper_buffer'),
          seconds: current.bufferSeconds,
          fps: _fps,
          encoder: enc,
          gameAudio: current.gameAudio,
          otherAudio: current.otherAudio,
          microphone: current.microphone,
        );
        if (context.mounted) buffering.value = isBuffering();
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

        ref
            .read(clipsControllerProvider.notifier)
            .add(GameClip(path: path, thumbPath: thumbPath));
        showToast(title: 'Clipper', subtitle: 'Clip Saved', isError: false);
      } catch (e) {
        showToast(
          title: 'Clipper',
          subtitle: 'Couldn\'t save the clip: $e',
          isError: true,
        );
      } finally {
        if (context.mounted) {
          saving.value = false;
        }
      }
    }

    // A new record time or audio choice only takes effect when the buffer is
    // restarted.
    ref.listen(
      settingsControllerProvider.select((s) {
        final v = s.value;
        if (v == null) return null;
        return (v.bufferSeconds, v.gameAudio, v.otherAudio, v.microphone);
      }),
      (previous, next) {
        if (previous == null || next == null || previous == next) return;
        restartQueue.value = restartQueue.value.then((_) async {
          if (!isBuffering()) return;
          await stop();
          await start();
        });
      },
    );

    Future<void> registerSaveHotKey() async {
      final hotKey = ref
          .read(settingsControllerProvider)
          .requireValue
          .saveHotKey;
      try {
        await hotKeyManager.register(
          hotKey,
          keyDownHandler: (_) => saveLatestClip(),
        );
      } catch (_) {
        show(
          'Couldn\'t register ${describeHotKey(hotKey)}. Another app may be '
          'using it. Pick a different shortcut in Settings.',
        );
      }
    }

    // Off while the settings page records a new shortcut; back on (with
    // whatever is saved by then) when it's done.
    ref.listen(hotKeyCaptureProvider, (_, capturing) {
      if (capturing) {
        hotKeyManager.unregister(AppSettings.defaultSaveHotKey);
      } else {
        registerSaveHotKey();
      }
    });

    useEffect(() {
      encoder.value = controller.requireValue.encoder;
      registerSaveHotKey();

      return () async {
        await stopBuffer();
        // Unregistering only looks at the identifier, which every
        // save-clip hotkey shares.
        hotKeyManager.unregister(AppSettings.defaultSaveHotKey);
      };
    }, const []);

    return Scaffold(
      appBar: AppBar(
        title: const Text('Clipper'),
        actions: [
          IconButton(
            tooltip: 'Settings',
            icon: const Icon(Icons.settings_outlined),
            onPressed: () => context.router.push(const SettingsRoute()),
          ),
          const SizedBox(width: 8),
        ],
      ),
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
                      ? 'Recording the last $bufferLabel'
                      : 'Replay buffer is off',
                ),
                subtitle: Text(
                  'Encoder: ${encoder.value ?? 'checking…'}\n'
                  'Press ${describeHotKey(settings.saveHotKey)} in game to '
                  'save a clip',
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
              label: Text(saving.value ? 'Saving…' : 'Save last $bufferLabel'),
            ),
            const SizedBox(height: 16),
            Text('Clips', style: theme.textTheme.titleMedium),
            const SizedBox(height: 8),
            Expanded(
              child: switch (clips) {
                AsyncData(value: final list) when list.isEmpty => Center(
                  child: Text(
                    'Saved clips show up here. They’re stored in\n${controller.requireValue.clipsDir}',
                    textAlign: TextAlign.center,
                    style: TextStyle(color: scheme.onSurfaceVariant),
                  ),
                ),
                AsyncData(value: final list) => GridView.builder(
                  gridDelegate: const SliverGridDelegateWithMaxCrossAxisExtent(
                    maxCrossAxisExtent: 320,
                    mainAxisSpacing: 12,
                    crossAxisSpacing: 12,
                    childAspectRatio: 1.3,
                  ),
                  itemCount: list.length,
                  itemBuilder: (context, i) => _ClipCard(clip: list[i]),
                ),
                AsyncError(:final error) => Center(
                  child: Text(
                    'Couldn\'t load your clips: $error',
                    textAlign: TextAlign.center,
                    style: TextStyle(color: scheme.error),
                  ),
                ),
                _ => const Center(child: CircularProgressIndicator()),
              },
            ),
          ],
        ),
      ),
    );
  }
}

class _ClipCard extends HookConsumerWidget {
  const _ClipCard({required this.clip});

  final GameClip clip;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final hovered = useState(false);
    final thumb = ref.watch(
      clipThumbnailProvider(clipPath: clip.path, thumbPath: clip.thumbPath),
    );
    final duration = ref.watch(clipDurationProvider(clipPath: clip.path));
    final placeholder = Icon(
      Icons.movie_outlined,
      size: 40,
      color: scheme.onSurfaceVariant,
    );

    return Card(
      clipBehavior: Clip.antiAlias,
      margin: EdgeInsets.zero,
      child: InkWell(
        onTap: () => context.router.push(ClipPlayerRoute(clip: clip)),
        onHover: (value) => hovered.value = value,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(
              child: Stack(
                fit: StackFit.expand,
                children: [
                  ColoredBox(
                    color: scheme.surfaceContainerHighest,
                    child: switch (thumb) {
                      AsyncData(value: final path) => Image.file(
                        File(path),
                        fit: BoxFit.cover,
                        errorBuilder: (_, _, _) => placeholder,
                      ),
                      AsyncError() => placeholder,
                      _ => const Center(
                        child: SizedBox.square(
                          dimension: 24,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        ),
                      ),
                    },
                  ),
                  AnimatedOpacity(
                    opacity: hovered.value ? 1 : 0,
                    duration: const Duration(milliseconds: 150),
                    child: const Center(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: Colors.black45,
                          shape: BoxShape.circle,
                        ),
                        child: Padding(
                          padding: EdgeInsets.all(6),
                          child: Icon(Icons.play_arrow, color: Colors.white),
                        ),
                      ),
                    ),
                  ),
                  if (duration case AsyncData(value: final d))
                    Positioned(
                      left: 8,
                      bottom: 8,
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          color: Colors.black54,
                          borderRadius: BorderRadius.circular(4),
                        ),
                        child: Padding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 6,
                            vertical: 2,
                          ),
                          child: Text(
                            _formatDuration(d),
                            style: theme.textTheme.labelSmall?.copyWith(
                              color: Colors.white,
                              fontFeatures: const [
                                FontFeature.tabularFigures(),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.only(left: 12, right: 4),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      p.basenameWithoutExtension(clip.path),
                      style: theme.textTheme.bodyMedium,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  IconButton(
                    tooltip: 'Show in folder',
                    icon: const Icon(Icons.folder_open, size: 20),
                    onPressed: () =>
                        Process.run('explorer.exe', ['/select,', clip.path]),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// 0:07, 1:05, 1:02:09 — rounded to the nearest second.
String _formatDuration(Duration d) {
  final total = (d.inMilliseconds / 1000).round();
  final h = total ~/ 3600;
  final m = (total % 3600) ~/ 60;
  final s = (total % 60).toString().padLeft(2, '0');
  return h > 0 ? '$h:${m.toString().padLeft(2, '0')}:$s' : '$m:$s';
}
