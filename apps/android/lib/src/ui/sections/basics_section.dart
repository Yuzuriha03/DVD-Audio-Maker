import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../services/app_controller.dart';
import '../../services/platform_service.dart';
import '../../theme/app_theme.dart';
import '../formatting.dart';
import '../widgets/common.dart';
import '../widgets/expressive.dart';
import '../widgets/motion.dart';

/// Folders, disc options and the advanced profile settings.
class BasicsSection extends StatelessWidget {
  const BasicsSection({
    super.key,
    required this.controller,
    this.onOpenSettings,
  });

  final AppController controller;

  /// Opens the settings page, where advanced options are switched on.
  final VoidCallback? onOpenSettings;

  Future<void> _pickDirectory(
    BuildContext context,
    String current,
    ValueChanged<DirectorySelection> apply, {
    bool linkForNative = true,
  }) async {
    try {
      final picked = await controller.pickDirectory(
        current,
        linkForNative: linkForNative,
      );
      if (picked == null || picked.isEmpty) {
        return;
      }
      apply(picked);
    } catch (error) {
      if (!context.mounted) {
        return;
      }
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(error.toString())));
    }
  }

  void _pickSource(BuildContext context) {
    final settings = controller.settings;
    _pickDirectory(
      context,
      settings.source,
      (selection) => controller.update(() {
        settings.source = selection.displayPath;
        settings.sourceTreeUri = selection.treeUri;
        // The mirror is built when a task starts, so the picker never blocks
        // on copying a large folder.
        settings.sourceStagingPath = '';
        settings.sourceMirrorDirty = true;
      }),
    );
  }

  void _pickFinal(BuildContext context) {
    final settings = controller.settings;
    _pickDirectory(
      context,
      settings.finalDir,
      (selection) => controller.update(() {
        settings.finalDir = selection.displayPath;
        settings.finalTreeUri = selection.treeUri;
      }),
      linkForNative: false,
    );
  }

  @override
  Widget build(BuildContext context) {
    final strings = controller.strings;
    final settings = controller.settings;
    return PageColumn(
      children: <Widget>[
        ReadinessCard(controller: controller),
        groupGap,
        SettingsGroup(
          title: strings.sectionFolders,
          children: <Widget>[
            PathTile(
              key: const ValueKey('source-folder'),
              title: strings.sourceDir,
              value: settings.source,
              icon: Icons.library_music_outlined,
              chooseLabel: strings.choose,
              emptyLabel: strings.notSelected,
              browseTooltip: strings.browse,
              required: true,
              onBrowse: () => _pickSource(context),
            ),
            PathTile(
              key: const ValueKey('final-folder'),
              title: strings.finalDir,
              value: settings.finalDir,
              icon: Icons.save_outlined,
              chooseLabel: strings.choose,
              emptyLabel: strings.notSelected,
              browseTooltip: strings.browse,
              required: true,
              onBrowse: () => _pickFinal(context),
            ),
          ],
        ),
        groupGap,
        SettingsGroup(
          title: strings.sectionDisc,
          children: <Widget>[
            SettingTile(
              icon: Icons.title_rounded,
              title: strings.discTitle,
              below: SettingTextField(
                value: settings.title,
                hint: 'DVD-Audio',
                onChanged: (value) =>
                    controller.update(() => settings.title = value),
              ),
            ),
            SettingTile(
              icon: Icons.album_outlined,
              title: strings.discCapacity,
              subtitle: strings.capacitySummary(
                formatGigabytes(settings.discBytes),
              ),
              below: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  ConnectedButtonGroup<String>(
                    key: const ValueKey('capacity-group'),
                    values: const <String>['dvd5', 'dvd9', 'custom'],
                    labels: <String>['DVD5', 'DVD9', strings.capacityCustom],
                    selected: settings.capacityOption,
                    onSelected: (value) => controller.update(() {
                      settings.capacity = switch (value) {
                        'dvd9' => 1,
                        'custom' => 2,
                        _ => 0,
                      };
                    }),
                  ),
                  AnimatedSize(
                    duration: springDuration(
                      context,
                      SpringCurve.defaultSpatial,
                    ),
                    curve: SpringCurve.defaultSpatial,
                    alignment: Alignment.topCenter,
                    child: settings.capacity == 2
                        ? Padding(
                            padding: const EdgeInsets.only(top: 12),
                            child: SettingTextField(
                              label: strings.customBytes,
                              value: settings.customBytes,
                              keyboardType: TextInputType.number,
                              inputFormatters: <TextInputFormatter>[
                                FilteringTextInputFormatter.digitsOnly,
                              ],
                              onChanged: (value) => controller.update(
                                () => settings.customBytes = value,
                              ),
                            ),
                          )
                        : const SizedBox(width: double.infinity),
                  ),
                ],
              ),
            ),
          ],
        ),
        groupGap,
        if (settings.advanced)
          SettingsGroup(
            title: strings.sectionAdvanced,
            children: <Widget>[
              SettingTile(
                icon: Icons.label_outline_rounded,
                title: strings.isoPrefix,
                below: SettingTextField(
                  value: settings.isoPrefix,
                  hint: settings.title.isEmpty ? null : settings.title,
                  onChanged: (value) =>
                      controller.update(() => settings.isoPrefix = value),
                ),
              ),
              SettingTile(
                icon: Icons.format_list_numbered_rounded,
                title: strings.groupTrackLimit,
                trailing: NumberStepper(
                  value: settings.groupTrackLimit,
                  min: 1,
                  max: 99,
                  decreaseTooltip: strings.decrease,
                  increaseTooltip: strings.increase,
                  onChanged: (value) =>
                      controller.update(() => settings.groupTrackLimit = value),
                ),
              ),
              SwitchTile(
                icon: Icons.folder_copy_outlined,
                title: strings.keepTmp,
                value: settings.keepTmp,
                onChanged: (value) =>
                    controller.update(() => settings.keepTmp = value),
              ),
            ],
          )
        else
          NoteCard(
            text: strings.advancedHiddenHint,
            icon: Icons.tune_rounded,
            action: onOpenSettings == null
                ? null
                : TextButton(
                    onPressed: onOpenSettings,
                    child: Text(strings.openSettings),
                  ),
          ),
      ],
    );
  }
}

/// Summary at the top of the setup page: what is still missing before a
/// build can start, and the chosen output format at a glance.
class ReadinessCard extends StatelessWidget {
  const ReadinessCard({super.key, required this.controller});

  final AppController controller;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final strings = controller.strings;
    final settings = controller.settings;
    final external = settings.audioMode == 'external';
    final checks = <(String, bool)>[
      (strings.sourceDir, settings.source.trim().isNotEmpty),
      (strings.finalDir, settings.finalDir.trim().isNotEmpty),
      if (external)
        (strings.externalDir, settings.externalDir.trim().isNotEmpty),
    ];
    final ready = checks.every((check) => check.$2);
    final background = ready
        ? scheme.primaryContainer
        : scheme.surfaceContainerHigh;
    final foreground = ready ? scheme.onPrimaryContainer : scheme.onSurface;
    final chips = <String>[
      _modeLabel(settings.audioMode),
      if (!external) ..._formatLabels(),
      settings.capacityOption == 'custom'
          ? formatGigabytes(settings.discBytes)
          : settings.capacityOption.toUpperCase(),
      if (settings.menu) strings.tabMenu,
    ];
    return AnimatedContainer(
      duration: springDuration(context, SpringCurve.defaultEffects) * 2,
      curve: SpringCurve.defaultEffects,
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(32),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              SpringBounce(
                trigger: ready,
                from: 0.7,
                child: ShapeIcon(
                  icon: ready ? Icons.check_rounded : Icons.album_rounded,
                  size: 56,
                  shape: ready
                      ? MaterialShapes.cookie12Sided
                      : MaterialShapes.clover4Leaf,
                  background: ready
                      ? scheme.primary
                      : scheme.secondaryContainer,
                  foreground: ready
                      ? scheme.onPrimary
                      : scheme.onSecondaryContainer,
                ),
              ),
              const SizedBox(width: 16),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      ready ? strings.readyTitle : strings.notReadyTitle,
                      style: theme.textTheme.titleLarge?.copyWith(
                        color: foreground,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      ready ? strings.readyBody : strings.notReadyBody,
                      style: theme.textTheme.bodyMedium?.copyWith(
                        color: foreground.withAlpha(204),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          // The checklist collapses on a spatial spring once every folder
          // is chosen.
          AnimatedSize(
            duration: springDuration(context, SpringCurve.defaultSpatial),
            curve: SpringCurve.defaultSpatial,
            alignment: Alignment.topCenter,
            child: ready
                ? const SizedBox(width: double.infinity)
                : Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: <Widget>[
                      const SizedBox(height: 14),
                      for (final (label, done) in checks)
                        Padding(
                          padding: const EdgeInsets.only(top: 4),
                          child: Row(
                            children: <Widget>[
                              Icon(
                                done
                                    ? Icons.check_circle_rounded
                                    : Icons.radio_button_unchecked_rounded,
                                size: 20,
                                color: done ? scheme.primary : scheme.outline,
                              ),
                              const SizedBox(width: 10),
                              Expanded(
                                child: Text(
                                  label,
                                  style: theme.textTheme.bodyMedium?.copyWith(
                                    color: foreground,
                                    decoration: done
                                        ? TextDecoration.lineThrough
                                        : null,
                                    decorationColor: foreground.withAlpha(128),
                                  ),
                                ),
                              ),
                            ],
                          ),
                        ),
                    ],
                  ),
          ),
          const SizedBox(height: 16),
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: <Widget>[
              for (final chip in chips)
                if (chip.isNotEmpty)
                  Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 12,
                      vertical: 6,
                    ),
                    decoration: BoxDecoration(
                      color: ready
                          ? scheme.primary.withAlpha(36)
                          : scheme.surfaceContainerHighest,
                      borderRadius: BorderRadius.circular(999),
                    ),
                    child: Text(
                      chip,
                      style: theme.textTheme.labelMedium?.copyWith(
                        color: foreground,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
            ],
          ),
        ],
      ),
    );
  }

  String _modeLabel(String mode) {
    final strings = controller.strings;
    return switch (mode) {
      'lpcm' => strings.modeLpcm,
      'external' => strings.modeExternal,
      '' => '',
      _ when mode.startsWith('mlp') => 'MLP',
      _ => mode,
    };
  }

  List<String> _formatLabels() {
    final settings = controller.settings;
    final rateIndex = settings.sampleRates.indexOf(settings.sampleRate);
    return <String>[
      if (rateIndex >= 0) settings.sampleRateLabels[rateIndex],
      if (settings.bits.isNotEmpty) '${settings.bits} bit',
    ];
  }
}
