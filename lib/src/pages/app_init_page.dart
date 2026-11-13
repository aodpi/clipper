import 'dart:io';

import 'package:auto_route/annotations.dart';
import 'package:clipper/src/rust/api/recorder.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:window_manager/window_manager.dart';

@RoutePage()
class AppInitPage extends HookWidget {
  const AppInitPage({super.key});

  @override
  Widget build(BuildContext context) {
    void _show(String message) {
      if (!context.mounted) {
        return;
      }
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(message)));
    }

    Future<void> _init() async {
      final window = WindowManager.instance.getCurrent();
      final ffmpegPath = p.join(
        File(Platform.resolvedExecutable).parent.path,
        'ffmpeg.exe',
      );

      if (!File(ffmpegPath).existsSync()) {
        return;
      }

      final encoder = await detectEncoder(ffmpegPath: ffmpegPath);

      final tmp = await getTemporaryDirectory();
      try {
        await startBuffer(
          ffmpegPath: ffmpegPath,
          bufferDir: p.join(tmp.path, 'clipper_buffer'),
          seconds: 30,
          fps: 60,
          encoder: encoder,
        );
      } catch (e) {
        _show('Couldn’t start the replay buffer: $e');
      }
    }

    return Scaffold(
      body: FutureBuilder(
        future: _init(),
        builder: (ctx, snapshot) {
          return Center(child: LinearProgressIndicator());
        },
      ),
    );
  }
}
