import 'dart:io';

import 'package:auto_route/auto_route.dart';
import 'package:clipper/src/models/models.dart';
import 'package:clipper/src/providers/app_init_controller.dart';
import 'package:clipper/src/providers/clips_controller.dart';
import 'package:clipper/src/rust/api/clipboard.dart';
import 'package:clipper/src/rust/api/thumbnail.dart';
import 'package:clipper/src/rust/api/trim.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:hooks_riverpod/hooks_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:media_kit/media_kit.dart';
import 'package:media_kit_video/media_kit_video.dart';
import 'package:path/path.dart' as p;
import 'package:share_plus/share_plus.dart';

@RoutePage()
class ClipPlayerPage extends HookConsumerWidget {
  const ClipPlayerPage({super.key, required this.clip});

  final GameClip clip;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final player = useMemoized(Player.new);
    final videoController = useMemoized(() => VideoController(player));

    final playing = useStream(player.stream.playing, initialData: false);
    final position = useStream(
      player.stream.position,
      initialData: Duration.zero,
    );
    final duration = useStream(
      player.stream.duration,
      initialData: Duration.zero,
    );

    // Trim range in milliseconds. A null end means "until the end of the clip".
    final trimStart = useState(0.0);
    final trimEnd = useState<double?>(null);
    final trimming = useState(false);
    final sharing = useState(false);

    useEffect(() {
      player.open(Media(clip.path));
      return player.dispose;
    }, [player]);

    // Keep playback inside the trim range so the user previews what they'll get.
    useEffect(() {
      final sub = player.stream.position.listen((pos) {
        final end = trimEnd.value;
        if (end != null && pos.inMilliseconds >= end && player.state.playing) {
          player.seek(Duration(milliseconds: trimStart.value.round()));
        }
      });
      return sub.cancel;
    }, [player]);

    final totalMs = (duration.data ?? Duration.zero).inMilliseconds.toDouble();
    final ready = totalMs > 0;
    final endMs = (trimEnd.value ?? totalMs).clamp(0.0, totalMs);
    final startMs = trimStart.value.clamp(0.0, endMs);
    final posMs = (position.data ?? Duration.zero).inMilliseconds
        .toDouble()
        .clamp(0.0, totalMs);
    final isTrimmed = ready && (startMs > 0 || endMs < totalMs);
    final canEdit = ready && !trimming.value;

    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    void show(String message) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(message)));
    }

    void seek(double ms) => player.seek(Duration(milliseconds: ms.round()));

    Future<void> togglePlay() async {
      if (!ready) return;
      if (!player.state.playing && isTrimmed) {
        final pos = player.state.position.inMilliseconds;
        if (pos < startMs || pos >= endMs - 50) seek(startMs);
      }
      await player.playOrPause();
    }

    Future<void> saveTrim() async {
      if (!isTrimmed || trimming.value) {
        return;
      }

      trimming.value = true;

      await player.pause();

      final init = ref.read(appInitControllerProvider).requireValue;

      try {
        final path = await trimClip(
          ffmpegPath: init.ffmpegPath,
          clipPath: clip.path,
          startMs: startMs.round(),
          endMs: endMs.round(),
        );
        final thumbPath = await createThumbnail(
          ffmpegPath: init.ffmpegPath,
          clipPath: path,
          thumbPath: p.join(
            init.clipsDir,
            'thumbnails',
            '${p.basenameWithoutExtension(path)}.jpeg',
          ),
        );
        final trimmed = GameClip(path: path, thumbPath: thumbPath);
        ref.read(clipsControllerProvider.notifier).add(trimmed);
        if (!context.mounted) return;
        show('Saved ${p.basename(path)}');
        context.pop();
      } catch (e) {
        show('Couldn\'t trim the clip: $e');
      } finally {
        if (context.mounted) {
          trimming.value = false;
        }
      }
    }

    Future<void> share(BuildContext buttonContext) async {
      if (sharing.value) return;
      sharing.value = true;
      final box = buttonContext.findRenderObject() as RenderBox?;
      try {
        await SharePlus.instance.share(
          ShareParams(
            files: [XFile(clip.path, mimeType: 'video/mp4')],
            sharePositionOrigin: box == null
                ? null
                : box.localToGlobal(Offset.zero) & box.size,
          ),
        );
      } catch (e) {
        show('Couldn\'t share the clip: $e');
      } finally {
        if (context.mounted) sharing.value = false;
      }
    }

    Future<void> copy() async {
      try {
        await copyFileToClipboard(path: clip.path);
        show('Clip copied. Paste it into Discord, Explorer or a chat.');
      } catch (e) {
        show('Couldn\'t copy the clip: $e');
      }
    }

    return CallbackShortcuts(
      bindings: {
        const SingleActivator(LogicalKeyboardKey.space): togglePlay,
        const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
            seek((posMs - 5000).clamp(0, totalMs)),
        const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
            seek((posMs + 5000).clamp(0, totalMs)),
      },
      child: Focus(
        autofocus: true,
        child: Scaffold(
          appBar: AppBar(
            title: Text(p.basename(clip.path)),
            actions: [
              IconButton(
                tooltip: 'Show in folder',
                icon: const Icon(Icons.folder_open),
                onPressed: () =>
                    Process.run('explorer.exe', ['/select,', clip.path]),
              ),
              IconButton(
                tooltip: 'Copy clip',
                icon: const Icon(Icons.copy),
                onPressed: copy,
              ),
              Builder(
                builder: (buttonContext) => IconButton(
                  tooltip: 'Share',
                  icon: const Icon(Icons.share),
                  onPressed: sharing.value ? null : () => share(buttonContext),
                ),
              ),
              const SizedBox(width: 8),
            ],
          ),
          body: Padding(
            padding: const EdgeInsets.all(24),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Expanded(
                  child: ClipRRect(
                    borderRadius: BorderRadius.circular(12),
                    child: GestureDetector(
                      onTap: togglePlay,
                      child: Video(
                        controller: videoController,
                        controls: NoVideoControls,
                      ),
                    ),
                  ),
                ),
                const SizedBox(height: 12),
                Row(
                  children: [
                    IconButton.filledTonal(
                      tooltip: playing.data! ? 'Pause' : 'Play',
                      onPressed: ready ? togglePlay : null,
                      icon: Icon(
                        playing.data! ? Icons.pause : Icons.play_arrow,
                      ),
                    ),
                    Expanded(
                      child: Slider(
                        value: posMs,
                        max: ready ? totalMs : 1,
                        onChanged: ready ? seek : null,
                      ),
                    ),
                    Text(
                      '${_format(posMs)} / ${_format(totalMs)}',
                      style: theme.textTheme.bodyMedium?.copyWith(
                        fontFeatures: const [FontFeature.tabularFigures()],
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 8),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.fromLTRB(16, 12, 16, 12),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Row(
                          children: [
                            Icon(Icons.content_cut, color: scheme.primary),
                            const SizedBox(width: 8),
                            Text('Trim', style: theme.textTheme.titleSmall),
                            const Spacer(),
                            Text(
                              '${_format(startMs)} – ${_format(endMs)}'
                              '  (${_format(endMs - startMs)})',
                              style: TextStyle(color: scheme.onSurfaceVariant),
                            ),
                          ],
                        ),
                        RangeSlider(
                          values: RangeValues(startMs, endMs),
                          max: ready ? totalMs : 1,
                          labels: RangeLabels(_format(startMs), _format(endMs)),
                          onChanged: canEdit
                              ? (v) {
                                  // Scrub to whichever handle moved.
                                  if (v.start != startMs) seek(v.start);
                                  if (v.end != endMs) seek(v.end);
                                  trimStart.value = v.start;
                                  trimEnd.value = v.end;
                                }
                              : null,
                        ),
                        Row(
                          children: [
                            TextButton(
                              onPressed: canEdit
                                  ? () =>
                                        trimStart.value = posMs.clamp(0, endMs)
                                  : null,
                              child: const Text('Set start here'),
                            ),
                            TextButton(
                              onPressed: canEdit
                                  ? () => trimEnd.value = posMs.clamp(
                                      startMs,
                                      totalMs,
                                    )
                                  : null,
                              child: const Text('Set end here'),
                            ),
                            TextButton(
                              onPressed: isTrimmed && !trimming.value
                                  ? () {
                                      trimStart.value = 0;
                                      trimEnd.value = null;
                                    }
                                  : null,
                              child: const Text('Reset'),
                            ),
                            const Spacer(),
                            FilledButton.icon(
                              onPressed: isTrimmed && !trimming.value
                                  ? saveTrim
                                  : null,
                              icon: trimming.value
                                  ? const SizedBox.square(
                                      dimension: 18,
                                      child: CircularProgressIndicator(
                                        strokeWidth: 2,
                                      ),
                                    )
                                  : const Icon(Icons.save_alt),
                              label: Text(
                                trimming.value
                                    ? 'Saving…'
                                    : 'Save trimmed copy',
                              ),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

String _format(double ms) {
  final d = Duration(milliseconds: ms.round());
  final s = d.inSeconds.remainder(60).toString().padLeft(2, '0');
  final tenths = d.inMilliseconds.remainder(1000) ~/ 100;
  return '${d.inMinutes}:$s.$tenths';
}
