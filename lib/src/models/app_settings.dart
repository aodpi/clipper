import 'package:flutter/services.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:material_ui/material_ui.dart';

/// User preferences, persisted as JSON by the settings controller.
@immutable
class AppSettings {
  const new({
    required this.saveHotKey,
    required this.bufferSeconds,
    this.closeToTray = true,
  });

  /// Falls back to the default for any field that is missing or unreadable,
  /// so a damaged settings file never stops the app from starting.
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
    );
  }

  /// Every save-clip hotkey uses this identifier, so registering a new one
  /// replaces the old combination and keeps its handler.
  static const saveHotKeyId = 'clipper.save-clip';

  /// Record times offered in the settings page.
  static const bufferSecondsOptions = [15, 30, 45, 60, 90, 120, 180, 300];

  static const defaultBufferSeconds = 30;

  static AppSettings get defaults => AppSettings(
    saveHotKey: defaultSaveHotKey,
    bufferSeconds: defaultBufferSeconds,
  );

  static HotKey get defaultSaveHotKey => HotKey(
    identifier: saveHotKeyId,
    key: PhysicalKeyboardKey.f8,
    modifiers: [HotKeyModifier.alt],
    scope: HotKeyScope.system,
  );

  final HotKey saveHotKey;
  final int bufferSeconds;

  /// The window's close button hides Clipper to the tray (recording keeps
  /// going) instead of quitting.
  final bool closeToTray;

  AppSettings copyWith({
    HotKey? saveHotKey,
    int? bufferSeconds,
    bool? closeToTray,
  }) => AppSettings(
    saveHotKey: saveHotKey ?? this.saveHotKey,
    bufferSeconds: bufferSeconds ?? this.bufferSeconds,
    closeToTray: closeToTray ?? this.closeToTray,
  );

  Map<String, dynamic> toJson() => {
    'saveHotKey': saveHotKey.toJson(),
    'bufferSeconds': bufferSeconds,
    'closeToTray': closeToTray,
  };
}

/// "Ctrl+Shift+F8" style label for a hotkey.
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

/// "45 seconds", "1 minute", "1 min 30 s".
String describeSeconds(int seconds) {
  if (seconds < 60) return '$seconds seconds';
  final minutes = seconds ~/ 60;
  final rest = seconds % 60;
  if (rest == 0) return minutes == 1 ? '1 minute' : '$minutes minutes';
  return '$minutes min $rest s';
}
