import 'dart:io';

import 'package:flutter/services.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path/path.dart' as p;

@immutable
class AppSettings {
  const new({
    required this.saveHotKey,
    required this.bufferSeconds,
    required this.clipsDir,
    this.closeToTray = true,
  });

  factory AppSettings.fromJson(Map<String, dynamic> json) {
    HotKey hotKey;
    try {
      final parsed = HotKey.fromJson(
        (json['saveHotKey'] as Map).cast<String, dynamic>(),
      );
      hotKey = HotKey(
        identifier: saveHotKeyId,
        key: parsed.physicalKey,
        modifiers: parsed.modifiers,
        scope: HotKeyScope.system,
      );
    } catch (_) {
      hotKey = defaultSaveHotKey;
    }

    final seconds = json['bufferSeconds'];

    return AppSettings(
      saveHotKey: hotKey,
      bufferSeconds: seconds is int && seconds >= 5 && seconds <= 600
          ? seconds
          : defaultBufferSeconds,
      closeToTray: json['closeToTray'] is bool ? json['closeToTray'] : true,
      clipsDir:
          json['clips_dir'] ??
          p.join(
            Platform.environment['USERPROFILE'] ?? Directory.current.path,
            'Videos',
            'Clipper',
          ),
    );
  }

  static const saveHotKeyId = 'clipper.save-clip';
  static const bufferSecondsOptions = [15, 30, 45, 60, 90, 120, 180, 300];
  static const defaultBufferSeconds = 30;

  static AppSettings get defaults => AppSettings(
    saveHotKey: defaultSaveHotKey,
    bufferSeconds: defaultBufferSeconds,
    clipsDir: p.join(
      Platform.environment['USERPROFILE'] ?? Directory.current.path,
      'Videos',
      'Clipper',
    ),
  );

  static HotKey get defaultSaveHotKey => HotKey(
    identifier: saveHotKeyId,
    key: PhysicalKeyboardKey.f8,
    modifiers: [HotKeyModifier.alt],
    scope: HotKeyScope.system,
  );

  final HotKey saveHotKey;
  final int bufferSeconds;
  final String clipsDir;

  final bool closeToTray;

  AppSettings copyWith({
    HotKey? saveHotKey,
    int? bufferSeconds,
    String? clipsDir,
    bool? closeToTray,
  }) => AppSettings(
    saveHotKey: saveHotKey ?? this.saveHotKey,
    bufferSeconds: bufferSeconds ?? this.bufferSeconds,
    closeToTray: closeToTray ?? this.closeToTray,
    clipsDir: clipsDir ?? this.clipsDir,
  );

  Map<String, dynamic> toJson() => {
    'saveHotKey': saveHotKey.toJson(),
    'bufferSeconds': bufferSeconds,
    'clips_dir': clipsDir,
    'closeToTray': closeToTray,
  };
}

String describeHotKey(HotKey hotKey) => [
  for (final m in hotKey.modifiers ?? const <HotKeyModifier>[])
    switch (m) {
      HotKeyModifier.alt => 'Alt',
      HotKeyModifier.control => 'Ctrl',
      HotKeyModifier.shift => 'Shift',
      HotKeyModifier.meta => 'Win',
      HotKeyModifier.capsLock => 'Caps Lock',
      HotKeyModifier.fn => 'Fn',
    },
  hotKey.physicalKey.keyLabel,
].join('+');

String describeSeconds(int seconds) {
  if (seconds < 60) return '$seconds seconds';
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  if (rest == 0) return minutes == 1 ? '1 minute' : '$minutes minutes';
  return '$minutes min $rest s';
}
