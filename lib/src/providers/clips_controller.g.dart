// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'clips_controller.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning

@ProviderFor(ClipsController)
final clipsControllerProvider = ClipsControllerProvider._();

final class ClipsControllerProvider
    extends $AsyncNotifierProvider<ClipsController, List<GameClip>> {
  ClipsControllerProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'clipsControllerProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$clipsControllerHash();

  @$internal
  @override
  ClipsController create() => ClipsController();
}

String _$clipsControllerHash() => r'4ce2831c8593a51868e06d4954d0204e7a7e50cd';

abstract class _$ClipsController extends $AsyncNotifier<List<GameClip>> {
  FutureOr<List<GameClip>> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<AsyncValue<List<GameClip>>, List<GameClip>>;
    final element =
        ref.element
            as $ClassProviderElement<
              AnyNotifier<AsyncValue<List<GameClip>>, List<GameClip>>,
              AsyncValue<List<GameClip>>,
              Object?,
              Object?
            >;
    return element.handleCreate(ref, build);
  }
}

/// The thumbnail file for a clip, generated first if it doesn't exist yet.
/// Resolves to the thumbnail path.

@ProviderFor(clipThumbnail)
final clipThumbnailProvider = ClipThumbnailFamily._();

/// The thumbnail file for a clip, generated first if it doesn't exist yet.
/// Resolves to the thumbnail path.

final class ClipThumbnailProvider
    extends $FunctionalProvider<AsyncValue<String>, String, FutureOr<String>>
    with $FutureModifier<String>, $FutureProvider<String> {
  /// The thumbnail file for a clip, generated first if it doesn't exist yet.
  /// Resolves to the thumbnail path.
  ClipThumbnailProvider._({
    required ClipThumbnailFamily super.from,
    required ({String clipPath, String thumbPath}) super.argument,
  }) : super(
         retry: null,
         name: r'clipThumbnailProvider',
         isAutoDispose: false,
         dependencies: null,
         $allTransitiveDependencies: null,
       );

  @override
  String debugGetCreateSourceHash() => _$clipThumbnailHash();

  @override
  String toString() {
    return r'clipThumbnailProvider'
        ''
        '$argument';
  }

  @$internal
  @override
  $FutureProviderElement<String> $createElement($ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<String> create(Ref ref) {
    final argument = this.argument as ({String clipPath, String thumbPath});
    return clipThumbnail(
      ref,
      clipPath: argument.clipPath,
      thumbPath: argument.thumbPath,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is ClipThumbnailProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$clipThumbnailHash() => r'541e14aa08c7d2ca5580f319618cbd0e7940032d';

/// The thumbnail file for a clip, generated first if it doesn't exist yet.
/// Resolves to the thumbnail path.

final class ClipThumbnailFamily extends $Family
    with
        $FunctionalFamilyOverride<
          FutureOr<String>,
          ({String clipPath, String thumbPath})
        > {
  ClipThumbnailFamily._()
    : super(
        retry: null,
        name: r'clipThumbnailProvider',
        dependencies: null,
        $allTransitiveDependencies: null,
        isAutoDispose: false,
      );

  /// The thumbnail file for a clip, generated first if it doesn't exist yet.
  /// Resolves to the thumbnail path.

  ClipThumbnailProvider call({
    required String clipPath,
    required String thumbPath,
  }) => ClipThumbnailProvider._(
    argument: (clipPath: clipPath, thumbPath: thumbPath),
    from: this,
  );

  @override
  String toString() => r'clipThumbnailProvider';
}

/// Length of a clip, read from the mp4 header (cheap, no ffmpeg involved).
/// Kept alive so each clip is read once per app run: clips never change after
/// they're written (trimming creates a new file), so the value can't go stale.

@ProviderFor(clipDuration)
final clipDurationProvider = ClipDurationFamily._();

/// Length of a clip, read from the mp4 header (cheap, no ffmpeg involved).
/// Kept alive so each clip is read once per app run: clips never change after
/// they're written (trimming creates a new file), so the value can't go stale.

final class ClipDurationProvider
    extends
        $FunctionalProvider<AsyncValue<Duration>, Duration, FutureOr<Duration>>
    with $FutureModifier<Duration>, $FutureProvider<Duration> {
  /// Length of a clip, read from the mp4 header (cheap, no ffmpeg involved).
  /// Kept alive so each clip is read once per app run: clips never change after
  /// they're written (trimming creates a new file), so the value can't go stale.
  ClipDurationProvider._({
    required ClipDurationFamily super.from,
    required String super.argument,
  }) : super(
         retry: null,
         name: r'clipDurationProvider',
         isAutoDispose: false,
         dependencies: null,
         $allTransitiveDependencies: null,
       );

  @override
  String debugGetCreateSourceHash() => _$clipDurationHash();

  @override
  String toString() {
    return r'clipDurationProvider'
        ''
        '($argument)';
  }

  @$internal
  @override
  $FutureProviderElement<Duration> $createElement($ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<Duration> create(Ref ref) {
    final argument = this.argument as String;
    return clipDuration(ref, clipPath: argument);
  }

  @override
  bool operator ==(Object other) {
    return other is ClipDurationProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$clipDurationHash() => r'371f9e67526bb391f9e652012f79cf334052ea24';

/// Length of a clip, read from the mp4 header (cheap, no ffmpeg involved).
/// Kept alive so each clip is read once per app run: clips never change after
/// they're written (trimming creates a new file), so the value can't go stale.

final class ClipDurationFamily extends $Family
    with $FunctionalFamilyOverride<FutureOr<Duration>, String> {
  ClipDurationFamily._()
    : super(
        retry: null,
        name: r'clipDurationProvider',
        dependencies: null,
        $allTransitiveDependencies: null,
        isAutoDispose: false,
      );

  /// Length of a clip, read from the mp4 header (cheap, no ffmpeg involved).
  /// Kept alive so each clip is read once per app run: clips never change after
  /// they're written (trimming creates a new file), so the value can't go stale.

  ClipDurationProvider call({required String clipPath}) =>
      ClipDurationProvider._(argument: clipPath, from: this);

  @override
  String toString() => r'clipDurationProvider';
}
