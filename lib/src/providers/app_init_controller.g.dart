// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'app_init_controller.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning

@ProviderFor(AppInitController)
final appInitControllerProvider = AppInitControllerProvider._();

final class AppInitControllerProvider
    extends $AsyncNotifierProvider<AppInitController, AppInitState> {
  AppInitControllerProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'appInitControllerProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$appInitControllerHash();

  @$internal
  @override
  AppInitController create() => AppInitController();
}

String _$appInitControllerHash() => r'889380f5ace8dfcd8a260480ce7698416f77ebeb';

abstract class _$AppInitController extends $AsyncNotifier<AppInitState> {
  FutureOr<AppInitState> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<AppInitState>, AppInitState>;
    final element =
        ref.element
            as $ClassProviderElement<
              AnyNotifier<AsyncValue<AppInitState>, AppInitState>,
              AsyncValue<AppInitState>,
              Object?,
              Object?
            >;
    return element.handleCreate(ref, build);
  }
}
