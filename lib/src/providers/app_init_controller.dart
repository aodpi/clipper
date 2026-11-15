import 'dart:io';

import 'package:clipper/src/rust/api/recorder.dart';
import 'package:flutter/services.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';
import 'package:window_manager/window_manager.dart';

part 'app_init_controller.g.dart';

@Riverpod(keepAlive: true)
class AppInitController extends _$AppInitController {
  static const _bufferSeconds = 30;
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

    final saveHotKey = HotKey(
      key: PhysicalKeyboardKey.f8,
      modifiers: [HotKeyModifier.alt],
      scope: HotKeyScope.system,
    );

    WindowManager.instance.getCurrent()?.addListener((event) async {
      if (event is WindowCloseRequestedEvent) {
        await hotKeyManager.unregisterAll();
        await stopBuffer();
      }
    });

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
        seconds: _bufferSeconds,
        fps: _fps,
        encoder: detected,
      );
    } catch (e) {
      throw ErrorDescription('Couldn\'t start the replay buffer: $e');
    }

    return AppInitState(
      ffmpegPath: ffmpegPath,
      clipsDir: clipsDir,
      saveHotKey: saveHotKey,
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
    required this.saveHotKey,
    required this.encoder,
    required this.isBuffering,
  });

  final String ffmpegPath;
  final String clipsDir;
  final HotKey saveHotKey;
  final String encoder;
  final bool isBuffering;
}
