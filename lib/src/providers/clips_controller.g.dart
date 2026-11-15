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
         isAutoDispose: true,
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

String _$clipThumbnailHash() => r'00978faf59c5f539cb9c44e2928751dcb336f84c';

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
        isAutoDispose: true,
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
