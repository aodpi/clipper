import 'dart:convert';
import 'dart:io';

import 'package:clipper/src/models/models.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:path/path.dart' as p;
import 'package:path_provider/path_provider.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

part 'settings_controller.g.dart';

@Riverpod(keepAlive: true)
class SettingsController extends _$SettingsController {
  late File _file;

  @override
  Future<AppSettings> build() async {
    final dir = await getApplicationSupportDirectory();
    _file = File(p.join(dir.path, 'settings.json'));

    try {
      if (await _file.exists()) {
        final json = jsonDecode(await _file.readAsString());
        if (json is Map<String, dynamic>) return AppSettings.fromJson(json);
      }
    } catch (_) {
      // Unreadable file: start from defaults; the next save overwrites it.
    }
    return AppSettings.defaults;
  }

  Future<void> setSaveHotKey(HotKey hotKey) =>
      _save(state.requireValue.copyWith(saveHotKey: hotKey));

  Future<void> setBufferSeconds(int seconds) =>
      _save(state.requireValue.copyWith(bufferSeconds: seconds));

  Future<void> setCloseToTray(bool value) =>
      _save(state.requireValue.copyWith(closeToTray: value));

  Future<void> setGameAudio(bool value) =>
      _save(state.requireValue.copyWith(gameAudio: value));

  Future<void> setOtherAudio(bool value) =>
      _save(state.requireValue.copyWith(otherAudio: value));

  Future<void> setMicrophone(bool value) =>
      _save(state.requireValue.copyWith(microphone: value));

  Future<void> _save(AppSettings settings) async {
    state = AsyncData(settings);
    await _file.parent.create(recursive: true);
    await _file.writeAsString(
      const JsonEncoder.withIndent('  ').convert(settings.toJson()),
    );
  }
}

/// True while the settings page is waiting for a new shortcut. The home page
/// turns the save-clip hotkey off meanwhile, so pressing the current one
/// doesn't save a clip (and can be picked up by the settings page).
@Riverpod(keepAlive: true)
class HotKeyCapture extends _$HotKeyCapture {
  @override
  bool build() => false;

  void set(bool capturing) => state = capturing;
}
