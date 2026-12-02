import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'services/app_controller.dart';
import 'services/update_service.dart';
import 'theme/app_theme.dart';
import 'ui/home_screen.dart';
import 'ui/update_host.dart';

/// Application root: Material 3 Expressive light/dark theme, Material You
/// colors when enabled, and the adaptive shell.
class DvdaMakerApp extends StatelessWidget {
  const DvdaMakerApp({super.key, required this.controller, this.updateService});

  final AppController controller;
  final UpdateService? updateService;

  Widget _home() {
    final controller = this.controller;
    final updateService = this.updateService;
    final screen = HomeScreen(
      controller: controller,
      updateService: updateService,
    );
    if (updateService == null) {
      return screen;
    }
    return UpdateHost(
      service: updateService,
      strings: controller.strings,
      child: screen,
    );
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final settings = controller.settings;
        final seed = settings.dynamicColor ? controller.systemAccent : null;
        return MaterialApp(
          title: 'DVD-Audio Maker',
          debugShowCheckedModeBanner: false,
          theme: AppTheme.light(seed: seed),
          darkTheme: AppTheme.dark(seed: seed),
          themeMode: switch (settings.theme) {
            'light' => ThemeMode.light,
            'dark' => ThemeMode.dark,
            _ => ThemeMode.system,
          },
          // Edge-to-edge: transparent system bars whose icons follow the
          // active brightness.
          builder: (context, child) {
            final dark = Theme.of(context).brightness == Brightness.dark;
            return AnnotatedRegion<SystemUiOverlayStyle>(
              value:
                  (dark
                          ? SystemUiOverlayStyle.light
                          : SystemUiOverlayStyle.dark)
                      .copyWith(
                        statusBarColor: Colors.transparent,
                        systemNavigationBarColor: Colors.transparent,
                        systemNavigationBarContrastEnforced: false,
                      ),
              child: child ?? const SizedBox.shrink(),
            );
          },
          home: _home(),
        );
      },
    );
  }
}
