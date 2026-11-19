import 'dart:async';
import 'dart:io';

import 'package:clipper/src/providers/settings_controller.dart';
import 'package:clipper/src/rust/api/notify.dart';
import 'package:clipper/src/rust/api/recorder.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:nativeapi/nativeapi.dart' as native;
import 'package:path/path.dart' as p;
import 'package:riverpod_annotation/riverpod_annotation.dart';

part 'app_tray.g.dart';

/// The tray icon, and what the window's close button does: with
/// "close to tray" on it hides the window and Clipper keeps recording;
/// quitting is then done from the tray menu.
@Riverpod(keepAlive: true)
AppTray appTray(Ref ref) {
  final tray = AppTray._(ref);
  ref.onDispose(tray._disposeIcon);
  return tray;
}

class AppTray {
  AppTray._(this._ref) {
    _window = native.WindowManager.instance.getCurrent();
    _window?.addListener(_onWindowEvent);
    _createIcon();
  }

  final Ref _ref;
  native.Window? _window;

  // Held so their native handles aren't finalized while the icon is up.
  native.TrayIcon? _icon;
  // ignore: unused_field
  native.Menu? _menu;
  final _menuItems = <native.MenuItem>[];

  bool _quitting = false;
  bool _shutDown = false;
  bool _toldAboutTray = false;

  void _createIcon() {
    final icon = native.TrayIcon.create();
    if (icon == null) return;

    final iconPath = p.join(
      File(Platform.resolvedExecutable).parent.path,
      'data',
      'flutter_assets',
      'assets',
      'tray_icon.png',
    );
    icon.icon = native.Image.fromFile(iconPath);
    icon.setTooltip('Clipper');

    final menu = native.Menu.create();
    if (menu != null) {
      _addItem(menu, 'Open Clipper', show);
      menu.addSeparator();
      _addItem(menu, 'Quit Clipper', quit);
      icon.setContextMenu(menu);
      icon.setContextMenuTrigger(native.ContextMenuTrigger.rightClicked);
    }

    icon.addListener((event) {
      if (event is native.TrayIconClickedEvent ||
          event is native.TrayIconDoubleClickedEvent) {
        show();
      }
    });
    icon.setVisible(true);

    _icon = icon;
    _menu = menu;
  }

  void _addItem(native.Menu menu, String label, void Function() onClick) {
    final item = native.MenuItem.createWithLabelAndType(
      label,
      native.MenuItemType.normal,
    );
    if (item == null) return;
    item.addListener((event) {
      if (event is native.MenuItemClickedEvent) onClick();
    });
    menu.addItem(item);
    _menuItems.add(item);
  }

  void _onWindowEvent(native.WindowEvent event) {
    if (event is! native.WindowCloseRequestedEvent) return;

    final closeToTray =
        _ref.read(settingsControllerProvider).value?.closeToTray ?? true;
    if (closeToTray && !_quitting) {
      // Must be decided before any await, while the request is pending.
      event.request.cancel();
      _hide();
      return;
    }
    unawaited(_shutdown());
  }

  /// Brings the window back from the tray (or from minimized).
  void show() {
    final window = _window;
    if (window == null) return;
    if (window.isMinimized) window.restore();
    window.show();
    window.focus();
  }

  void _hide() {
    _window?.hide();
    if (_toldAboutTray) return;
    _toldAboutTray = true;
    showToast(
      title: 'Clipper is still running',
      subtitle: 'It keeps recording in the tray. Right-click the icon to quit.',
      isError: false,
    );
  }

  /// Stops recording and closes the app for real.
  Future<void> quit() async {
    _quitting = true;
    await _shutdown();
    final window = _window;
    if (window != null && native.Window.isCloseSupported() && window.close()) {
      return;
    }
    native.Application.instance.quit(0);
  }

  Future<void> _shutdown() async {
    if (_shutDown) return;
    _shutDown = true;
    _disposeIcon();
    await hotKeyManager.unregisterAll();
    await stopBuffer();
  }

  void _disposeIcon() {
    _icon?.setVisible(false);
    _icon?.dispose();
    _icon = null;
    _menu = null;
    _menuItems.clear();
  }
}
