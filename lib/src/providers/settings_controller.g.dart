// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'settings_controller.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning

@ProviderFor(SettingsController)
final settingsControllerProvider = SettingsControllerProvider._();

final class SettingsControllerProvider
    extends $AsyncNotifierProvider<SettingsController, AppSettings> {
  SettingsControllerProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'settingsControllerProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$settingsControllerHash();

  @$internal
  @override
  SettingsController create() => SettingsController();
}

String _$settingsControllerHash() =>
    r'10427e664409b7aa52163168209be1194ad7fe58';

abstract class _$SettingsController extends $AsyncNotifier<AppSettings> {
  FutureOr<AppSettings> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<AppSettings>, AppSettings>;
    final element =
        ref.element
            as $ClassProviderElement<
              AnyNotifier<AsyncValue<AppSettings>, AppSettings>,
              AsyncValue<AppSettings>,
              Object?,
              Object?
            >;
    return element.handleCreate(ref, build);
  }
}

/// True while the settings page is waiting for a new shortcut. The home page
/// turns the save-clip hotkey off meanwhile, so pressing the current one
/// doesn't save a clip (and can be picked up by the settings page).

@ProviderFor(HotKeyCapture)
final hotKeyCaptureProvider = HotKeyCaptureProvider._();

/// True while the settings page is waiting for a new shortcut. The home page
/// turns the save-clip hotkey off meanwhile, so pressing the current one
/// doesn't save a clip (and can be picked up by the settings page).
final class HotKeyCaptureProvider
    extends $NotifierProvider<HotKeyCapture, bool> {
  /// True while the settings page is waiting for a new shortcut. The home page
  /// turns the save-clip hotkey off meanwhile, so pressing the current one
  /// doesn't save a clip (and can be picked up by the settings page).
  HotKeyCaptureProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'hotKeyCaptureProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$hotKeyCaptureHash();

  @$internal
  @override
  HotKeyCapture create() => HotKeyCapture();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(bool value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<bool>(value),
    );
  }
}

String _$hotKeyCaptureHash() => r'cd77a7da9bd8cbbc505873eebd56a59fea7e92b9';

/// True while the settings page is waiting for a new shortcut. The home page
/// turns the save-clip hotkey off meanwhile, so pressing the current one
/// doesn't save a clip (and can be picked up by the settings page).

abstract class _$HotKeyCapture extends $Notifier<bool> {
  bool build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<bool, bool>;
    final element =
        ref.element
            as $ClassProviderElement<
              AnyNotifier<bool, bool>,
              bool,
              Object?,
              Object?
            >;
    return element.handleCreate(ref, build);
  }
}
