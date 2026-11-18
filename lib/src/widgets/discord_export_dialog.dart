import 'dart:async';
import 'dart:io';

import 'package:clipper/src/models/models.dart';
import 'package:clipper/src/providers/app_init_controller.dart';
import 'package:clipper/src/rust/api/clipboard.dart';
import 'package:clipper/src/rust/api/discord.dart';
import 'package:file_selector/file_selector.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:flutter_rust_bridge/flutter_rust_bridge.dart';
import 'package:hooks_riverpod/hooks_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:super_drag_and_drop/super_drag_and_drop.dart';

/// Discord upload limits, per account tier.
enum DiscordSizeLimit {
  free('Free', 20),
  basic('Nitro Basic', 50),
  nitro('Nitro', 1024);

  const DiscordSizeLimit(this.label, this.megabytes);

  final String label;
  final int megabytes;

  int get bytes => megabytes * 1024 * 1024;
}

/// Opens the "Export for Discord" dialog for `[startMs, endMs)` of [clip].
Future<void> showDiscordExportDialog(
  BuildContext context, {
  required GameClip clip,
  required int startMs,
  required int endMs,
  required bool isTrimmed,
}) {
  return showDialog<void>(
    context: context,
    barrierDismissible: false,
    builder: (_) => DiscordExportDialog(
      clip: clip,
      startMs: startMs,
      endMs: endMs,
      isTrimmed: isTrimmed,
    ),
  );
}

sealed class _Phase {
  const _Phase();
}

class _Choosing extends _Phase {
  const _Choosing([this.error]);
  final String? error;
}

class _Converting extends _Phase {
  const _Converting(this.progress);
  final double progress;
}

class _Done extends _Phase {
  const _Done(this.path, this.bytes);
  final String path;
  final int bytes;
}

class DiscordExportDialog extends HookConsumerWidget {
  const DiscordExportDialog({
    super.key,
    required this.clip,
    required this.startMs,
    required this.endMs,
    required this.isTrimmed,
  });

  final GameClip clip;
  final int startMs;
  final int endMs;
  final bool isTrimmed;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final limit = useState(DiscordSizeLimit.free);
    final phase = useState<_Phase>(const _Choosing());
    final subscription = useRef<StreamSubscription<double>?>(null);

    // Closing the dialog mid-conversion stops ffmpeg.
    useEffect(
      () => () {
        if (subscription.value != null) {
          subscription.value!.cancel();
          cancelDiscordExport();
        }
      },
      const [],
    );

    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    void show(String message) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(message)));
    }

    Future<void> convert() async {
      final init = ref.read(appInitControllerProvider).requireValue;
      final tmp = await getTemporaryDirectory();
      final stem = p.basenameWithoutExtension(clip.path);
      final outPath = p.join(
        tmp.path,
        'clipper_discord',
        '${stem}_discord.mp4',
      );

      phase.value = const _Converting(0);
      subscription.value =
          exportForDiscord(
            ffmpegPath: init.ffmpegPath,
            clipPath: clip.path,
            outPath: outPath,
            startMs: startMs,
            endMs: endMs,
            targetBytes: BigInt.from(limit.value.bytes),
          ).listen(
            (progress) {
              if (context.mounted) phase.value = _Converting(progress);
            },
            onError: (Object e) {
              subscription.value = null;
              if (!context.mounted) return;
              final message = e is AnyhowException ? e.message : '$e';
              phase.value = _Choosing(
                message.contains('Cancelled') ? null : message,
              );
            },
            onDone: () {
              if (subscription.value == null) return; // errored
              subscription.value = null;
              if (!context.mounted) return;
              phase.value = _Done(outPath, File(outPath).lengthSync());
            },
          );
    }

    Future<void> cancel() async {
      await cancelDiscordExport();
    }

    Future<void> copy(String path) async {
      try {
        await copyFileToClipboard(path: path);
        show('Copied. Paste it into a Discord chat with Ctrl+V.');
      } catch (e) {
        show('Couldn\'t copy the clip: $e');
      }
    }

    Future<void> saveAs(String path) async {
      final init = ref.read(appInitControllerProvider).requireValue;
      final location = await getSaveLocation(
        suggestedName: p.basename(path),
        initialDirectory: init.clipsDir,
        acceptedTypeGroups: const [
          XTypeGroup(label: 'MP4 video', extensions: ['mp4']),
        ],
      );
      if (location == null) return;
      var dest = location.path;
      if (p.extension(dest).isEmpty) dest = '$dest.mp4';
      try {
        await File(path).copy(dest);
        show('Saved ${p.basename(dest)}');
      } catch (e) {
        show('Couldn\'t save the clip: $e');
      }
    }

    final durationText = _format(endMs - startMs);

    final Widget content;
    final List<Widget> actions;
    switch (phase.value) {
      case _Choosing(:final error):
        content = Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(
              isTrimmed
                  ? 'Exports the trimmed part ($durationText) as an MP4 '
                        'small enough to upload to Discord.'
                  : 'Exports the clip ($durationText) as an MP4 small '
                        'enough to upload to Discord.',
            ),
            const SizedBox(height: 16),
            Text('Upload limit', style: theme.textTheme.labelLarge),
            const SizedBox(height: 8),
            SegmentedButton<DiscordSizeLimit>(
              segments: [
                for (final l in DiscordSizeLimit.values)
                  ButtonSegment(
                    value: l,
                    label: Text('${l.megabytes} MB'),
                    tooltip: l.label,
                  ),
              ],
              selected: {limit.value},
              onSelectionChanged: (s) => limit.value = s.first,
            ),
            const SizedBox(height: 6),
            Text(
              '${limit.value.label} accounts can upload up to '
              '${limit.value.megabytes} MB. Lower limits mean lower quality.',
              style: theme.textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
            if (error != null) ...[
              const SizedBox(height: 16),
              Text(error, style: TextStyle(color: scheme.error)),
            ],
          ],
        );
        actions = [
          TextButton(
            onPressed: () => Navigator.of(context).pop(),
            child: const Text('Cancel'),
          ),
          FilledButton.icon(
            onPressed: convert,
            icon: const Icon(Icons.auto_fix_high),
            label: const Text('Convert'),
          ),
        ];

      case _Converting(:final progress):
        content = Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text('Converting for ${limit.value.megabytes} MB…'),
            const SizedBox(height: 16),
            LinearProgressIndicator(value: progress),
            const SizedBox(height: 8),
            Text(
              '${(progress * 100).round()}%',
              textAlign: TextAlign.end,
              style: theme.textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
          ],
        );
        actions = [TextButton(onPressed: cancel, child: const Text('Cancel'))];

      case _Done(:final path, :final bytes):
        content = Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            _DraggableFile(path: path, bytes: bytes),
            const SizedBox(height: 8),
            Text(
              'Drag it into Discord, or copy it and paste with Ctrl+V.',
              textAlign: TextAlign.center,
              style: theme.textTheme.bodySmall?.copyWith(
                color: scheme.onSurfaceVariant,
              ),
            ),
            const SizedBox(height: 16),
            Row(
              children: [
                Expanded(
                  child: FilledButton.tonalIcon(
                    onPressed: () => copy(path),
                    icon: const Icon(Icons.copy),
                    label: const Text('Copy'),
                  ),
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: FilledButton.tonalIcon(
                    onPressed: () => saveAs(path),
                    icon: const Icon(Icons.save_alt),
                    label: const Text('Save as…'),
                  ),
                ),
              ],
            ),
          ],
        );
        actions = [
          TextButton(
            onPressed: () => Process.run('explorer.exe', ['/select,', path]),
            child: const Text('Show in folder'),
          ),
          FilledButton(
            onPressed: () => Navigator.of(context).pop(),
            child: const Text('Done'),
          ),
        ];
    }

    return AlertDialog(
      icon: const Icon(Icons.send),
      title: const Text('Export for Discord'),
      content: SizedBox(width: 420, child: content),
      actions: actions,
    );
  }
}

/// A card showing the exported file that can be dragged out of the app.
class _DraggableFile extends StatelessWidget {
  const _DraggableFile({required this.path, required this.bytes});

  final String path;
  final int bytes;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    return DragItemWidget(
      allowedOperations: () => [DropOperation.copy],
      dragItemProvider: (request) {
        final item = DragItem(suggestedName: p.basename(path));
        item.add(Formats.fileUri(Uri.file(path)));
        return item;
      },
      child: DraggableWidget(
        child: MouseRegion(
          cursor: SystemMouseCursors.grab,
          child: Material(
            color: scheme.primaryContainer,
            borderRadius: BorderRadius.circular(12),
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Row(
                children: [
                  Icon(
                    Icons.movie_outlined,
                    size: 36,
                    color: scheme.onPrimaryContainer,
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          p.basename(path),
                          overflow: TextOverflow.ellipsis,
                          style: theme.textTheme.titleSmall?.copyWith(
                            color: scheme.onPrimaryContainer,
                          ),
                        ),
                        Text(
                          '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB',
                          style: theme.textTheme.bodySmall?.copyWith(
                            color: scheme.onPrimaryContainer,
                          ),
                        ),
                      ],
                    ),
                  ),
                  Icon(Icons.drag_indicator, color: scheme.onPrimaryContainer),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

String _format(int ms) {
  final d = Duration(milliseconds: ms);
  final s = d.inSeconds.remainder(60).toString().padLeft(2, '0');
  return '${d.inMinutes}:$s';
}
