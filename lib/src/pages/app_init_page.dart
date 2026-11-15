import 'package:auto_route/auto_route.dart';
import 'package:clipper/src/core/app_router.dart';
import 'package:clipper/src/providers/app_init_controller.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

@RoutePage()
class AppInitPage extends ConsumerWidget {
  const AppInitPage({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    ref.listen(appInitControllerProvider, (prev, next) {
      next.whenData((data) {
        context.replaceRoute(HomeRoute());
      });
    });

    return Scaffold(body: Center(child: CircularProgressIndicator.adaptive()));
  }
}
