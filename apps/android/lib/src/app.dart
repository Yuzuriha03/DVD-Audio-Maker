import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'services/app_controller.dart';
import 'services/update_service.dart';
import 'theme/app_theme.dart';
import 'ui/home_screen.dart';
import 'ui/update_host.dart';

/// Application root: Material 3 Expressive light/dark theme, live Material You
/// palette tracking when enabled, and the adaptive shell.
class DvdaMakerApp extends StatefulWidget {
  const DvdaMakerApp({super.key, required this.controller, this.updateService});

  final AppController controller;
  final UpdateService? updateService;

  @override
  State<DvdaMakerApp> createState() => _DvdaMakerAppState();
}

class _DvdaMakerAppState extends State<DvdaMakerApp>
    with WidgetsBindingObserver {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      unawaited(widget.controller.refreshSystemPalette());
    }
  }

  Widget _home() {
    final controller = widget.controller;
    final updateService = widget.updateService;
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
    final controller = widget.controller;
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final settings = controller.settings;
        final palette = settings.dynamicColor ? controller.systemPalette : null;
        return MaterialApp(
          title: 'DVD-Audio Maker',
          debugShowCheckedModeBanner: false,
          theme: AppTheme.light(palette: palette),
          darkTheme: AppTheme.dark(palette: palette),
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
