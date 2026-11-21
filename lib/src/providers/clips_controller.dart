import 'dart:io';

import 'package:clipper/src/models/models.dart';
import 'package:clipper/src/providers/app_init_controller.dart';
import 'package:clipper/src/rust/api/clip_info.dart';
import 'package:clipper/src/rust/api/thumbnail.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';
import 'package:path/path.dart' as p;
part 'clips_controller.g.dart';

@Riverpod(keepAlive: true)
class ClipsController extends _$ClipsController {
  @override
  Future<List<GameClip>> build() async {
    final appInit = await ref.watch(appInitControllerProvider.future);

    final dir = Directory(appInit.clipsDir);
    if (!await dir.exists()) {
      return const [];
    }

    final videos = <({File file, DateTime modified})>[];
    await for (final entity in dir.list()) {
      if (entity is File && p.extension(entity.path).toLowerCase() == '.mp4') {
        videos.add((file: entity, modified: await entity.lastModified()));
      }
    }
    videos.sort((a, b) => b.modified.compareTo(a.modified));

    return [
      for (final v in videos)
        GameClip(
          path: v.file.path,
          thumbPath: p.join(
            appInit.clipsDir,
            'thumbnails',
            '${p.basenameWithoutExtension(v.file.path)}.jpeg',
          ),
        ),
    ];
  }

  void add(GameClip clip) {
    state = AsyncData([clip, ...?state.value]);
  }
}

/// The thumbnail file for a clip, generated first if it doesn't exist yet.
/// Resolves to the thumbnail path.
@Riverpod(keepAlive: true)
Future<String> clipThumbnail(
  Ref ref, {
  required String clipPath,
  required String thumbPath,
}) async {
  if (await File(thumbPath).exists()) return thumbPath;

  final appInit = await ref.watch(appInitControllerProvider.future);
  return _oneAtATime(
    () => createThumbnail(
      ffmpegPath: appInit.ffmpegPath,
      clipPath: clipPath,
      thumbPath: thumbPath,
    ),
  );
}

/// Length of a clip, read from the mp4 header (cheap, no ffmpeg involved).
/// Kept alive so each clip is read once per app run: clips never change after
/// they're written (trimming creates a new file), so the value can't go stale.
@Riverpod(keepAlive: true)
Future<Duration> clipDuration(Ref ref, {required String clipPath}) async {
  final ms = await clipDurationMs(clipPath: clipPath);
  return Duration(milliseconds: ms);
}

/// Runs thumbnail jobs one after another, in the order cards ask for them.
/// Queued here rather than in Rust so waiting jobs don't tie up the bridge's
/// worker threads (which saving a clip also needs).
Future<void> _queue = Future.value();

Future<T> _oneAtATime<T>(Future<T> Function() job) {
  final result = _queue.then((_) => job());
  _queue = result.then((_) {}, onError: (_) {});
  return result;
}
