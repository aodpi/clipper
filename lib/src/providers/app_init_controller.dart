import 'dart:io';

import 'package:clipper/src/providers/app_tray.dart';
import 'package:clipper/src/providers/settings_controller.dart';
import 'package:clipper/src/rust/api/recorder.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

part 'app_init_controller.g.dart';

@Riverpod(keepAlive: true)
class AppInitController extends _$AppInitController {
  static const _fps = 60;

  @override
  Future<AppInitState> build() async {
    final ffmpegPath = p.join(
      File(Platform.resolvedExecutable).parent.path,
      'ffmpeg.exe',
    );

    final clipsDir = p.join(
      Platform.environment['USERPROFILE'] ?? Directory.current.path,
      'Videos',
      'Clipper',
    );

    // Read once: later changes are applied by the home page, without
    // re-running startup (encoder detection etc.).
    final settings = await ref.read(settingsControllerProvider.future);

    // Tray icon + close button handling (incl. stopping the recorder on quit).
    ref.read(appTrayProvider);

    if (!File(ffmpegPath).existsSync()) {
      throw ErrorDescription(
        'ffmpeg.exe is missing. Put it in windows/ffmpeg/ and rebuild.',
      );
    }

    final detected = await detectEncoder(ffmpegPath: ffmpegPath);

    final tmp = await getTemporaryDirectory();

    try {
      await startBuffer(
        ffmpegPath: ffmpegPath,
        bufferDir: p.join(tmp.path, 'clipper_buffer'),
        seconds: settings.bufferSeconds,
        fps: _fps,
        encoder: detected,
        gameAudio: settings.gameAudio,
        otherAudio: settings.otherAudio,
        microphone: settings.microphone,
      );
    } catch (e) {
      throw ErrorDescription('Couldn\'t start the replay buffer: $e');
    }

    return AppInitState(
      ffmpegPath: ffmpegPath,
      clipsDir: clipsDir,
      encoder: detected,
      isBuffering: isBuffering(),
    );
  }
}

@immutable
class AppInitState {
  const new({
    required this.ffmpegPath,
    required this.clipsDir,
    required this.encoder,
    required this.isBuffering,
  });

  final String ffmpegPath;
  final String clipsDir;
  final String encoder;
  final bool isBuffering;
}
