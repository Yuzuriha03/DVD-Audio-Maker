import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../services/app_controller.dart';
import '../../services/platform_service.dart';
import '../../theme/app_theme.dart';
import '../formatting.dart';
import '../widgets/common.dart';
import '../widgets/expressive.dart';
import '../widgets/motion.dart';
import 'audio_section.dart';

enum ReadinessTarget {
  sourceDir,
  finalDir,
  externalDir,
  audioMode,
  sampleRate,
  bits,
  discCapacity,
  menu,
}

/// Folders, disc options and the advanced profile settings.
class BasicsSection extends StatefulWidget {
  const BasicsSection({
    super.key,
    required this.controller,
    this.onOpenSettings,
    this.onOpenAudioTarget,
    this.onOpenMenuTarget,
  });

  final AppController controller;

  /// Opens the settings page, where advanced options are switched on.
  final VoidCallback? onOpenSettings;

  /// Opens the audio encoding page and focuses a specific audio setting.
  final ValueChanged<AudioFocusTarget>? onOpenAudioTarget;

  /// Opens the menu page and focuses the menu switch.
  final VoidCallback? onOpenMenuTarget;

  @override
  State<BasicsSection> createState() => _BasicsSectionState();
}

class _BasicsSectionState extends State<BasicsSection> {
  final GlobalKey _sourceFolderKey = GlobalKey();
  final GlobalKey _finalFolderKey = GlobalKey();
  final GlobalKey _capacityKey = GlobalKey();
  int _sourcePulse = 0;
  int _finalPulse = 0;
  int _capacityPulse = 0;

  AppController get controller => widget.controller;

  void _jumpToTarget(ReadinessTarget target) {
    switch (target) {
      case ReadinessTarget.externalDir:
        widget.onOpenAudioTarget?.call(AudioFocusTarget.externalDir);
        return;
      case ReadinessTarget.audioMode:
        widget.onOpenAudioTarget?.call(AudioFocusTarget.audioMode);
        return;
      case ReadinessTarget.sampleRate:
        widget.onOpenAudioTarget?.call(AudioFocusTarget.sampleRate);
        return;
      case ReadinessTarget.bits:
        widget.onOpenAudioTarget?.call(AudioFocusTarget.bits);
        return;
      case ReadinessTarget.menu:
        widget.onOpenMenuTarget?.call();
        return;
      case ReadinessTarget.sourceDir:
      case ReadinessTarget.finalDir:
      case ReadinessTarget.discCapacity:
        break;
    }
    setState(() {
      switch (target) {
        case ReadinessTarget.sourceDir:
          _sourcePulse++;
        case ReadinessTarget.finalDir:
          _finalPulse++;
        case ReadinessTarget.discCapacity:
          _capacityPulse++;
        case ReadinessTarget.externalDir:
        case ReadinessTarget.audioMode:
        case ReadinessTarget.sampleRate:
        case ReadinessTarget.bits:
        case ReadinessTarget.menu:
          break;
      }
    });
    final key = switch (target) {
      ReadinessTarget.sourceDir => _sourceFolderKey,
      ReadinessTarget.finalDir => _finalFolderKey,
      ReadinessTarget.discCapacity => _capacityKey,
      _ => _sourceFolderKey,
    };
    final ctx = key.currentContext;
    if (ctx != null) {
      Scrollable.ensureVisible(
        ctx,
        duration: springDuration(context, SpringCurve.defaultEffects) * 2,
        curve: SpringCurve.defaultEffects,
        alignment: 0.35,
      );
    }
  }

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
    final readinessCard = ReadinessCard(
      controller: controller,
      onSelectTarget: _jumpToTarget,
    );
    final foldersGroup = SettingsGroup(
      title: strings.sectionFolders,
      children: <Widget>[
        KeyedSubtree(
          key: _sourceFolderKey,
          child: PathTile(
            key: const ValueKey('source-folder'),
            title: strings.sourceDir,
            value: settings.source,
            icon: Icons.library_music_outlined,
            chooseLabel: strings.choose,
            emptyLabel: strings.notSelected,
            browseTooltip: strings.browse,
            required: true,
            highlightPulse: _sourcePulse,
            onBrowse: () => _pickSource(context),
          ),
        ),
        KeyedSubtree(
          key: _finalFolderKey,
          child: PathTile(
            key: const ValueKey('final-folder'),
            title: strings.finalDir,
            value: settings.finalDir,
            icon: Icons.save_outlined,
            chooseLabel: strings.choose,
            emptyLabel: strings.notSelected,
            browseTooltip: strings.browse,
            required: true,
            highlightPulse: _finalPulse,
            onBrowse: () => _pickFinal(context),
          ),
        ),
      ],
    );
    final discGroup = SettingsGroup(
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
        KeyedSubtree(
          key: _capacityKey,
          child: SettingTile(
            key: const ValueKey<String>('capacity-tile'),
            icon: Icons.album_outlined,
            title: strings.discCapacity,
            subtitle: strings.capacitySummary(
              formatGigabytes(settings.discBytes),
            ),
            highlightPulse: _capacityPulse,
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
                AnimatedReveal(
                  visible: settings.capacity == 2,
                  child: Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: SettingTextField(
                      label: strings.customBytes,
                      value: settings.customBytes,
                      keyboardType: TextInputType.number,
                      inputFormatters: <TextInputFormatter>[
                        FilteringTextInputFormatter.digitsOnly,
                      ],
                      onChanged: (value) =>
                          controller.update(() => settings.customBytes = value),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
    final advancedGroup = settings.advanced
        ? SettingsGroup(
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
        : NoteCard(
            text: strings.advancedHiddenHint,
            icon: Icons.tune_rounded,
            action: widget.onOpenSettings == null
                ? null
                : TextButton(
                    onPressed: widget.onOpenSettings,
                    child: Text(strings.openSettings),
                  ),
          );

    return LayoutBuilder(
      builder: (context, constraints) {
        if (constraints.maxWidth >= 860) {
          return Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 1200),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Expanded(
                    flex: 5,
                    child: StaggeredEntrance(
                      children: <Widget>[
                        readinessCard,
                        if (!settings.advanced) ...<Widget>[
                          const SizedBox(height: 16),
                          advancedGroup,
                        ],
                      ],
                    ),
                  ),
                  const SizedBox(width: 24),
                  Expanded(
                    flex: 6,
                    child: StaggeredEntrance(
                      children: <Widget>[
                        foldersGroup,
                        groupGap,
                        discGroup,
                        if (settings.advanced) ...<Widget>[
                          groupGap,
                          advancedGroup,
                        ],
                      ],
                    ),
                  ),
                ],
              ),
            ),
          );
        }
        return PageColumn(
          children: <Widget>[
            readinessCard,
            groupGap,
            foldersGroup,
            groupGap,
            discGroup,
            groupGap,
            advancedGroup,
          ],
        );
      },
    );
  }
}

/// Summary at the top of the setup page: what is still missing before a
/// build can start, and the chosen output format at a glance.
class ReadinessCard extends StatelessWidget {
  const ReadinessCard({
    super.key,
    required this.controller,
    this.onSelectTarget,
  });

  final AppController controller;
  final ValueChanged<ReadinessTarget>? onSelectTarget;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final strings = controller.strings;
    final settings = controller.settings;
    final external = settings.audioMode == 'external';
    final checks = <(ReadinessTarget, String, bool)>[
      (
        ReadinessTarget.sourceDir,
        strings.sourceDir,
        settings.source.trim().isNotEmpty &&
            (settings.sourceTreeUri.isNotEmpty ||
                settings.sourceStagingPath.isNotEmpty),
      ),
      (
        ReadinessTarget.finalDir,
        strings.finalDir,
        settings.finalDir.trim().isNotEmpty &&
            settings.finalTreeUri.isNotEmpty,
      ),
      if (external)
        (
          ReadinessTarget.externalDir,
          strings.externalDir,
          settings.externalDir.trim().isNotEmpty &&
              (settings.externalTreeUri.isNotEmpty ||
                  settings.externalStagingPath.isNotEmpty),
        ),
    ];
    final ready = checks.every((check) => check.$3);
    final background = ready
        ? scheme.primaryContainer
        : scheme.surfaceContainerHigh;
    final foreground = ready ? scheme.onPrimaryContainer : scheme.onSurface;
    final chips = <(ReadinessTarget, String)>[
      (ReadinessTarget.audioMode, _modeLabel(settings.audioMode)),
      if (!external) ..._formatChips(),
      (
        ReadinessTarget.discCapacity,
        settings.capacityOption == 'custom'
            ? formatGigabytes(settings.discBytes)
            : settings.capacityOption.toUpperCase(),
      ),
      if (settings.menu) (ReadinessTarget.menu, strings.tabMenu),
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
                child: FadeThroughSwap(
                  animateSize: true,
                  alignment: Alignment.topLeft,
                  enterOffset: const Offset(0, 4),
                  child: Column(
                    key: ValueKey<bool>(ready),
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
              ),
            ],
          ),
          // The checklist collapses smoothly once every folder is chosen.
          AnimatedReveal(
            visible: !ready,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                const SizedBox(height: 14),
                for (final (target, label, done) in checks)
                  Padding(
                    padding: const EdgeInsets.only(top: 2),
                    child: Material(
                      type: MaterialType.transparency,
                      child: InkWell(
                        key: ValueKey<String>(
                          'readiness-step-${target.name}',
                        ),
                        borderRadius: BorderRadius.circular(14),
                        splashColor: scheme.primary.withAlpha(28),
                        highlightColor: scheme.primary.withAlpha(18),
                        onTap: onSelectTarget == null
                            ? null
                            : () {
                                HapticFeedback.selectionClick();
                                onSelectTarget!(target);
                              },
                        child: Padding(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 8,
                            vertical: 7,
                          ),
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
                              if (onSelectTarget != null) ...<Widget>[
                                const SizedBox(width: 8),
                                Icon(
                                  Icons.chevron_right_rounded,
                                  size: 18,
                                  color: done
                                      ? scheme.outline
                                      : scheme.primary,
                                ),
                              ],
                            ],
                          ),
                        ),
                      ),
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
              for (final (target, label) in chips)
                if (label.isNotEmpty)
                  Material(
                    color: ready
                        ? scheme.primary.withAlpha(36)
                        : scheme.surfaceContainerHighest,
                    animationDuration:
                        springDuration(context, SpringCurve.defaultEffects) * 2,
                    borderRadius: BorderRadius.circular(999),
                    clipBehavior: Clip.antiAlias,
                    child: InkWell(
                      key: ValueKey<String>('readiness-chip-${target.name}'),
                      borderRadius: BorderRadius.circular(999),
                      splashColor: scheme.primary.withAlpha(32),
                      highlightColor: scheme.primary.withAlpha(20),
                      onTap: onSelectTarget == null
                          ? null
                          : () {
                              HapticFeedback.selectionClick();
                              onSelectTarget!(target);
                            },
                      child: Padding(
                        padding: const EdgeInsets.symmetric(
                          horizontal: 12,
                          vertical: 6,
                        ),
                        child: Text(
                          label,
                          style: theme.textTheme.labelMedium?.copyWith(
                            color: foreground,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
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

  List<(ReadinessTarget, String)> _formatChips() {
    final settings = controller.settings;
    final rateIndex = settings.sampleRates.indexOf(settings.sampleRate);
    return <(ReadinessTarget, String)>[
      if (rateIndex >= 0)
        (ReadinessTarget.sampleRate, settings.sampleRateLabels[rateIndex]),
      if (settings.bits.isNotEmpty)
        (ReadinessTarget.bits, '${settings.bits} bit'),
    ];
  }
}
