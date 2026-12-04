import 'package:auto_route/auto_route.dart';
import 'package:clipper/src/models/models.dart';
import 'package:clipper/src/providers/settings_controller.dart';
import 'package:flutter/services.dart';
import 'package:flutter_hooks/flutter_hooks.dart';
import 'package:hooks_riverpod/hooks_riverpod.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:material_ui/material_ui.dart';

@RoutePage()
class SettingsPage extends HookConsumerWidget {
  const SettingsPage({super.key});

  static final _standaloneKeys = {
    PhysicalKeyboardKey.f1,
    PhysicalKeyboardKey.f2,
    PhysicalKeyboardKey.f3,
    PhysicalKeyboardKey.f4,
    PhysicalKeyboardKey.f5,
    PhysicalKeyboardKey.f6,
    PhysicalKeyboardKey.f7,
    PhysicalKeyboardKey.f8,
    PhysicalKeyboardKey.f9,
    PhysicalKeyboardKey.f10,
    PhysicalKeyboardKey.f11,
    PhysicalKeyboardKey.f12,
    PhysicalKeyboardKey.f13,
    PhysicalKeyboardKey.f14,
    PhysicalKeyboardKey.f15,
    PhysicalKeyboardKey.f16,
    PhysicalKeyboardKey.f17,
    PhysicalKeyboardKey.f18,
    PhysicalKeyboardKey.f19,
    PhysicalKeyboardKey.f20,
    PhysicalKeyboardKey.f21,
    PhysicalKeyboardKey.f22,
    PhysicalKeyboardKey.f23,
    PhysicalKeyboardKey.f24,
    PhysicalKeyboardKey.pause,
    PhysicalKeyboardKey.scrollLock,
  };

  static const _shortcutModifiers = [
    HotKeyModifier.control,
    HotKeyModifier.alt,
    HotKeyModifier.shift,
    HotKeyModifier.meta,
  ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settings = ref.watch(settingsControllerProvider).requireValue;
    final capturing = useState(false);
    final captureHint = useState<String?>(null);
    final scheme = Theme.of(context).colorScheme;
    final hotKeyCapture = ref.read(hotKeyCaptureProvider.notifier);

    void startCapture() {
      capturing.value = true;
      hotKeyCapture.set(true);
    }

    void cancelCapture() {
      capturing.value = false;
      hotKeyCapture.set(false);
    }

    useEffect(
      () =>
          () => Future.microtask(() => hotKeyCapture.set(false)),
      const [],
    );

    void show(String message) {
      if (!context.mounted) return;
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(message)));
    }

    Future<void> applyHotKey(HotKey hotKey) async {
      final label = describeHotKey(hotKey);
      try {
        await hotKeyManager.register(hotKey);
        await ref
            .read(settingsControllerProvider.notifier)
            .setSaveHotKey(hotKey);
        show('Shortcut set to $label');
      } catch (_) {
        show('Couldn\'t use $label. Another app may already be using it.');
      } finally {
        hotKeyCapture.set(false);
      }
    }

    useEffect(() {
      if (!capturing.value) return null;

      bool onKey(KeyEvent event) {
        if (event is! KeyDownEvent) return true;
        final key = event.physicalKey;

        if (key == PhysicalKeyboardKey.escape) {
          cancelCapture();
          return true;
        }

        if (HotKeyModifier.values.any((m) => m.physicalKeys.contains(key))) {
          return true;
        }

        final modifiers = _shortcutModifiers
            .where((m) => m.isModifierPressed)
            .toList();
        if (modifiers.isEmpty && !_standaloneKeys.contains(key)) {
          captureHint.value =
              'Hold Ctrl, Alt, Shift or Win with that key, or use an F key.';
          return true;
        }

        capturing.value = false;
        applyHotKey(
          HotKey(
            identifier: AppSettings.saveHotKeyId,
            key: key,
            modifiers: modifiers,
            scope: HotKeyScope.system,
          ),
        );
        return true;
      }

      captureHint.value = null;
      HardwareKeyboard.instance.addHandler(onKey);
      return () => HardwareKeyboard.instance.removeHandler(onKey);
    }, [capturing.value]);

    return Scaffold(
      appBar: AppBar(title: const Text('Settings')),
      body: ListView(
        padding: const EdgeInsets.all(24),
        children: [
          Card(
            child: ListTile(
              leading: const Icon(Icons.keyboard),
              title: const Text('Save clip shortcut'),
              subtitle: Text(
                capturing.value
                    ? captureHint.value ??
                          'Press the new shortcut. Esc cancels.'
                    : 'Works while you\'re in a game, even when Clipper is in '
                          'the background.',
                style: capturing.value && captureHint.value != null
                    ? TextStyle(color: scheme.error)
                    : null,
              ),
              trailing: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (!capturing.value)
                    HotKeyVirtualView(hotKey: settings.saveHotKey),
                  const SizedBox(width: 16),
                  capturing.value
                      ? TextButton(
                          onPressed: cancelCapture,
                          child: const Text('Cancel'),
                        )
                      : OutlinedButton(
                          onPressed: startCapture,
                          child: const Text('Change'),
                        ),
                ],
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: ListTile(
              leading: const Icon(Icons.timer_outlined),
              title: const Text('Record time'),
              subtitle: const Text(
                'How much of the past each clip keeps. Changing it restarts '
                'the replay buffer.',
              ),
              trailing: DropdownButton<int>(
                value: settings.bufferSeconds,
                underline: const SizedBox.shrink(),
                items: [
                  for (final s in {
                    ...AppSettings.bufferSecondsOptions,
                    settings.bufferSeconds,
                  }.toList()..sort())
                    DropdownMenuItem(value: s, child: Text(describeSeconds(s))),
                ],
                onChanged: (s) {
                  if (s == null || s == settings.bufferSeconds) return;
                  ref
                      .read(settingsControllerProvider.notifier)
                      .setBufferSeconds(s);
                },
              ),
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: Column(
              children: [
                SwitchListTile(
                  secondary: const Icon(Icons.sports_esports_outlined),
                  title: const Text('Game audio'),
                  subtitle: const Text(
                    'Sound from the game: the app you last had fullscreen. '
                    'A game in a normal window is counted as other audio.',
                  ),
                  value: settings.gameAudio,
                  onChanged: (v) => ref
                      .read(settingsControllerProvider.notifier)
                      .setGameAudio(v),
                ),
                SwitchListTile(
                  secondary: const Icon(Icons.headset_outlined),
                  title: const Text('Other audio'),
                  subtitle: const Text(
                    'Everything else you hear: voice chat, music, videos, '
                    'notifications.',
                  ),
                  value: settings.otherAudio,
                  onChanged: (v) => ref
                      .read(settingsControllerProvider.notifier)
                      .setOtherAudio(v),
                ),
                SwitchListTile(
                  secondary: const Icon(Icons.mic_none),
                  title: const Text('Microphone'),
                  subtitle: const Text(
                    'Your default microphone in Windows sound settings.',
                  ),
                  value: settings.microphone,
                  onChanged: (v) => ref
                      .read(settingsControllerProvider.notifier)
                      .setMicrophone(v),
                ),
                const ListTile(
                  dense: true,
                  title: Text('Changing audio restarts the replay buffer.'),
                ),
              ],
            ),
          ),
          const SizedBox(height: 12),
          Card(
            child: SwitchListTile(
              secondary: const Icon(Icons.minimize),
              title: const Text('Close to tray'),
              subtitle: const Text(
                'The close button hides Clipper to the tray and it keeps '
                'recording. Quit from the tray icon\'s right-click menu.',
              ),
              value: settings.closeToTray,
              onChanged: (v) => ref
                  .read(settingsControllerProvider.notifier)
                  .setCloseToTray(v),
            ),
          ),
        ],
      ),
    );
  }
}
