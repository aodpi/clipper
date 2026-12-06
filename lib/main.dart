import 'package:clipper/src/core/app_router.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';
import 'package:media_kit/media_kit.dart';
import 'package:nativeapi/nativeapi.dart' show Point;
import 'package:shared_preferences/shared_preferences.dart';
import 'package:talker_riverpod_logger/talker_riverpod_logger.dart';

import 'package:clipper/src/rust/frb_generated.dart';
import 'package:window_manager/window_manager.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  MediaKit.ensureInitialized();

  final prefs = await SharedPreferences.getInstance();

  final width = prefs.getDouble('win_width') ?? 1280;
  final height = prefs.getDouble('win_height') ?? 720;
  final x = prefs.getDouble('win_x');
  final y = prefs.getDouble('win_y');

  final window = WindowManager.instance.getCurrent()!;

  window.setSize(Size(width, height).toNative(), false);
  window.minimumSize = const Size(640, 480).toNative();

  if (x == null || y == null) {
    window.center();
  } else {
    window.position = Point(x: x, y: y);
  }

  window.addListener(_onWindowEvent);

  window.show();

  runApp(
    ProviderScope(
      observers: [TalkerRiverpodObserver()],
      child: const ClipperApp(),
    ),
  );
}

class ClipperApp extends StatelessWidget {
  const ClipperApp({super.key});

  @override
  Widget build(BuildContext context) {
    final appRouter = AppRouter();

    return MaterialApp.router(
      routerConfig: appRouter.config(),
      title: 'Clipper',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        colorScheme: ColorScheme.fromSeed(
          seedColor: const Color(0xFF2F6BFF),
          brightness: Brightness.dark,
        ),
        useMaterial3: true,
      ),
    );
  }
}

Future<void> _onWindowEvent(WindowEvent event) async {
  final prefs = await SharedPreferences.getInstance();

  switch (event) {
    case WindowMovedEvent():
      prefs.setDouble('win_x', event.newPosition.x);
      prefs.setDouble('win_y', event.newPosition.y);
      break;
    case WindowResizedEvent():
      prefs.setDouble('win_width', event.newSize.width);
      prefs.setDouble('win_height', event.newSize.height);
      break;
    default:
      break;
  }
}
