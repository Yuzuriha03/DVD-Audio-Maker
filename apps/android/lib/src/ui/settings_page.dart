import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../localization/app_strings.dart';
import '../services/app_controller.dart';
import 'widgets/expressive.dart';
import 'widgets/motion.dart';
import 'widgets/page_header.dart';

/// App-wide preferences and maintenance actions.
///
/// Appearance stays available during a build; options that change the task
/// profile or its files are locked until the build ends.
class SettingsPage extends StatelessWidget {
  const SettingsPage({
    super.key,
    required this.controller,
    required this.onOpenProfile,
    required this.onSaveProfile,
    required this.onDiscardAndCleanup,
    required this.onOpenAbout,
  });

  final AppController controller;
  final VoidCallback onOpenProfile;
  final VoidCallback onSaveProfile;
  final VoidCallback onDiscardAndCleanup;
  final VoidCallback onOpenAbout;

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final strings = controller.strings;
        final settings = controller.settings;
        final running = controller.isRunning;
        final accentAvailable = controller.systemAccent != null;
        final background = Theme.of(context).colorScheme.surfaceContainer;
        return Scaffold(
          backgroundColor: background,
          body: NotificationListener<ScrollEndNotification>(
            onNotification: (notification) => PageHeader.snapScrollEnd(
              context,
              notification,
              hasSubtitle: false,
              hasLeading: true,
            ),
            child: CustomScrollView(
              slivers: <Widget>[
                PageHeader(
                  implyLeading: true,
                  background: background,
                  title: strings.settings,
                ),
                SliverPadding(
                  padding: EdgeInsets.fromLTRB(
                    16,
                    8,
                    16,
                    24 + MediaQuery.paddingOf(context).bottom,
                  ),
                  sliver: SliverToBoxAdapter(
                    child: PageColumn(
                    children: <Widget>[
                      AnimatedReveal(
                        visible: running,
                        child: Padding(
                          padding: const EdgeInsets.only(bottom: 24),
                          child: NoteCard(
                            text: strings.runningLocked,
                            icon: Icons.lock_outline_rounded,
                            tone: NoteTone.warning,
                          ),
                        ),
                      ),
                      SettingsGroup(
                        title: strings.sectionAppearance,
                        children: <Widget>[
                          SettingTile(
                            icon: Icons.palette_outlined,
                            title: strings.themeLabel,
                            below: ConnectedButtonGroup<String>(
                              key: const ValueKey('theme-group'),
                              values: const <String>['system', 'light', 'dark'],
                              labels: <String>[
                                strings.themeOptionSystem,
                                strings.themeOptionLight,
                                strings.themeOptionDark,
                              ],
                              selected: settings.theme,
                              onSelected: controller.setTheme,
                            ),
                          ),
                          SwitchTile(
                            switchKey: const ValueKey('dynamic-color-switch'),
                            icon: Icons.wallpaper_outlined,
                            title: strings.dynamicColor,
                            subtitle: accentAvailable
                                ? strings.dynamicColorHint
                                : strings.dynamicColorUnavailable,
                            value: accentAvailable && settings.dynamicColor,
                            enabled: accentAvailable,
                            onChanged: controller.setDynamicColor,
                          ),
                        ],
                      ),
                      groupGap,
                      SettingsGroup(
                        title: strings.language,
                        children: <Widget>[
                          for (final language in AppLanguage.values)
                            _LanguageTile(
                              language: language,
                              selected: settings.language == language.code,
                              enabled: !running,
                              onSelected: () {
                                HapticFeedback.selectionClick();
                                controller.setLanguage(language.code);
                              },
                            ),
                        ],
                      ),
                      groupGap,
                      SettingsGroup(
                        title: strings.sectionProduction,
                        children: <Widget>[
                          SwitchTile(
                            switchKey: const ValueKey(
                              'advanced-settings-switch',
                            ),
                            icon: Icons.tune_rounded,
                            title: strings.showAdvanced,
                            subtitle: strings.advancedSettingsHint,
                            value: settings.advanced,
                            enabled: !running,
                            onChanged: (value) => controller.update(
                              () => settings.advanced = value,
                            ),
                          ),
                        ],
                      ),
                      groupGap,
                      SettingsGroup(
                        title: strings.sectionProfile,
                        children: <Widget>[
                          SettingTile(
                            key: const ValueKey('open-profile'),
                            icon: Icons.file_open_outlined,
                            title: strings.openProfile,
                            subtitle: strings.profileHint,
                            enabled: !running,
                            onTap: onOpenProfile,
                            trailing: const Icon(Icons.chevron_right_rounded),
                          ),
                          SettingTile(
                            key: const ValueKey('save-profile'),
                            icon: Icons.save_as_outlined,
                            title: strings.saveProfile,
                            enabled: !running,
                            onTap: onSaveProfile,
                            trailing: const Icon(Icons.chevron_right_rounded),
                          ),
                        ],
                      ),
                      groupGap,
                      SettingsGroup(
                        title: strings.sectionMaintenance,
                        children: <Widget>[
                          SettingTile(
                            key: const ValueKey('discard-and-cleanup'),
                            icon: Icons.delete_sweep_outlined,
                            title: strings.discardAndCleanup,
                            subtitle: strings.discardAndCleanupBody,
                            enabled: !running,
                            onTap: onDiscardAndCleanup,
                          ),
                        ],
                      ),
                      groupGap,
                      SettingsGroup(
                        children: <Widget>[
                          SettingTile(
                            key: const ValueKey('about'),
                            icon: Icons.info_outline_rounded,
                            title: strings.authorCredits,
                            subtitle: strings.appTagline,
                            onTap: onOpenAbout,
                            trailing: const Icon(Icons.chevron_right_rounded),
                          ),
                        ],
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
          ),
        );
      },
    );
  }
}

class _LanguageTile extends StatelessWidget {
  const _LanguageTile({
    required this.language,
    required this.selected,
    required this.enabled,
    required this.onSelected,
  });

  final AppLanguage language;
  final bool selected;
  final bool enabled;
  final VoidCallback onSelected;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Semantics(
      inMutuallyExclusiveGroup: true,
      checked: selected,
      child: SettingTile(
        title: language.label,
        enabled: enabled,
        onTap: selected ? null : onSelected,
        trailing: FadeScaleSwitch(
          child: selected
              ? Icon(
                  Icons.check_circle_rounded,
                  key: const ValueKey('selected'),
                  color: scheme.primary,
                )
              : const SizedBox(key: ValueKey('idle'), width: 24, height: 24),
        ),
      ),
    );
  }
}
