import 'package:auto_route/auto_route.dart';
import 'package:clipper/src/models/models.dart';
import 'package:clipper/src/pages/pages.dart';
import 'package:material_ui/material_ui.dart';

part 'app_router.gr.dart';

@AutoRouterConfig()
class AppRouter extends RootStackRouter {
  @override
  List<AutoRoute> get routes => [
    AutoRoute(page: AppInitRoute.page, initial: true),
    AutoRoute(page: HomeRoute.page),
    AutoRoute(page: ClipPlayerRoute.page),
    AutoRoute(page: SettingsRoute.page),
  ];
}
