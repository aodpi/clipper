// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'app_tray.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning
/// The tray icon, and what the window's close button does: with
/// "close to tray" on it hides the window and Clipper keeps recording;
/// quitting is then done from the tray menu.

@ProviderFor(appTray)
final appTrayProvider = AppTrayProvider._();

/// The tray icon, and what the window's close button does: with
/// "close to tray" on it hides the window and Clipper keeps recording;
/// quitting is then done from the tray menu.

final class AppTrayProvider
    extends $FunctionalProvider<AppTray, AppTray, AppTray>
    with $Provider<AppTray> {
  /// The tray icon, and what the window's close button does: with
  /// "close to tray" on it hides the window and Clipper keeps recording;
  /// quitting is then done from the tray menu.
  AppTrayProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'appTrayProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$appTrayHash();

  @$internal
  @override
  $ProviderElement<AppTray> $createElement($ProviderPointer pointer) =>
      $ProviderElement(pointer);

  @override
  AppTray create(Ref ref) {
    return appTray(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(AppTray value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<AppTray>(value),
    );
  }
}

String _$appTrayHash() => r'2ec31adf43a1fd8df63e9b338d67238132f209e3';
