// dart format width=80
// GENERATED CODE - DO NOT MODIFY BY HAND

// **************************************************************************
// AutoRouterGenerator
// **************************************************************************

// ignore_for_file: type=lint
// coverage:ignore-file

part of 'app_router.dart';

/// generated route for
/// [AppInitPage]
class AppInitRoute extends PageRouteInfo<void> {
  const AppInitRoute({List<PageRouteInfo>? children})
    : super(AppInitRoute.name, initialChildren: children);

  static const String name = 'AppInitRoute';

  static PageInfo page = PageInfo(
    name,
    builder: (data) {
      return const AppInitPage();
    },
  );
}

/// generated route for
/// [ClipPlayerPage]
class ClipPlayerRoute extends PageRouteInfo<ClipPlayerRouteArgs> {
  ClipPlayerRoute({
    Key? key,
    required GameClip clip,
    List<PageRouteInfo>? children,
  }) : super(
         ClipPlayerRoute.name,
         args: ClipPlayerRouteArgs(key: key, clip: clip),
         initialChildren: children,
       );

  static const String name = 'ClipPlayerRoute';

  static PageInfo page = PageInfo(
    name,
    builder: (data) {
      final args = data.argsAs<ClipPlayerRouteArgs>();
      return ClipPlayerPage(key: args.key, clip: args.clip);
    },
  );
}

class ClipPlayerRouteArgs {
  const ClipPlayerRouteArgs({this.key, required this.clip});

  final Key? key;

  final GameClip clip;

  @override
  String toString() {
    return 'ClipPlayerRouteArgs{key: $key, clip: $clip}';
  }

  @override
  bool operator ==(Object other) {
    if (identical(this, other)) return true;
    if (other is! ClipPlayerRouteArgs) return false;
    return key == other.key && clip == other.clip;
  }

  @override
  int get hashCode => key.hashCode ^ clip.hashCode;
}

/// generated route for
/// [HomePage]
class HomeRoute extends PageRouteInfo<void> {
  const HomeRoute({List<PageRouteInfo>? children})
    : super(HomeRoute.name, initialChildren: children);

  static const String name = 'HomeRoute';

  static PageInfo page = PageInfo(
    name,
    builder: (data) {
      return const HomePage();
    },
  );
}

/// generated route for
/// [SettingsPage]
class SettingsRoute extends PageRouteInfo<void> {
  const SettingsRoute({List<PageRouteInfo>? children})
    : super(SettingsRoute.name, initialChildren: children);

  static const String name = 'SettingsRoute';

  static PageInfo page = PageInfo(
    name,
    builder: (data) {
      return const SettingsPage();
    },
  );
}
