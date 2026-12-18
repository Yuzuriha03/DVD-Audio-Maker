import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../services/app_controller.dart';
import '../../services/platform_service.dart';
import '../../theme/app_theme.dart';
import '../formatting.dart';
import '../widgets/adaptive_page_columns.dart';
import '../widgets/common.dart';
import '../widgets/expressive.dart';
import '../widgets/motion.dart';
import '../widgets/spring_button.dart';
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
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(error.toString())));
    }
  }

  void _pickSource(BuildContext context) {
    final settings = controller.settings;
    _pickDirectory(context, settings.source, controller.selectSourceDirectory);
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
            subtitleKey: settings.capacityOption,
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
                      'dvd9' => settings.catalog.dvd9Index,
                      'custom' => settings.catalog.customIndex,
                      _ => settings.catalog.dvd5Index,
                    };
                  }),
                ),
                AnimatedReveal(
                  visible: settings.capacity == settings.catalog.customIndex,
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
              LayoutBuilder(
                builder: (context, constraints) {
                  final textScale =
                      MediaQuery.textScalerOf(context).scale(16) / 16;
                  final compact =
                      constraints.maxWidth <
                      420 + 60 * (textScale - 1).clamp(0.0, 1.0);
                  final stepper = NumberStepper(
                    value: settings.groupTrackLimit,
                    min: settings.catalog.groupTrackLimitRange.min,
                    max: settings.catalog.groupTrackLimitRange.max,
                    decreaseTooltip: strings.decrease,
                    increaseTooltip: strings.increase,
                    onChanged: (value) => controller.update(
                      () => settings.groupTrackLimit = value,
                    ),
                  );
                  return SettingTile(
                    icon: Icons.format_list_numbered_rounded,
                    title: strings.groupTrackLimit,
                    trailing: compact ? null : stepper,
                    below: compact
                        ? Align(
                            alignment: AlignmentDirectional.centerStart,
                            child: FittedBox(
                              fit: BoxFit.scaleDown,
                              alignment: AlignmentDirectional.centerStart,
                              child: stepper,
                            ),
                          )
                        : null,
                  );
                },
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
                : SpringButton(
                    builder: (states) => TextButton(
                      statesController: states,
                      onPressed: widget.onOpenSettings,
                      child: Text(strings.openSettings),
                    ),
                  ),
          );

    return AdaptivePageColumns(
      // The advanced editor and its hint share one slot, including on tablets.
      secondLeadingIndex: 3,
      leadingSpacing: 16,
      children: <Widget>[
        readinessCard,
        foldersGroup,
        discGroup,
        FadeThroughSwap(animateSize: true, child: advancedGroup),
      ],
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
        settings.finalDir.trim().isNotEmpty && settings.finalTreeUri.isNotEmpty,
      ),
    ];
    final externalReady =
        settings.externalDir.trim().isNotEmpty &&
        (settings.externalTreeUri.isNotEmpty ||
            settings.externalStagingPath.isNotEmpty);
    final sampleRateIssue = external ? null : controller.sampleRateIssue;
    final bitsIssue = external ? null : controller.bitsIssue;
    final validSampleRate = sampleRateIssue == null;
    final validBits = bitsIssue == null;
    final ready =
        checks.every((check) => check.$3) &&
        (!external || externalReady) &&
        validSampleRate &&
        validBits;
    final chips = <(ReadinessTarget, String, bool)>[
      (ReadinessTarget.audioMode, _modeLabel(settings.audioMode), false),
      if (!external) ..._formatChips(validSampleRate, validBits),
      (
        ReadinessTarget.discCapacity,
        settings.capacityOption == 'custom'
            ? formatGigabytes(settings.discBytes)
            : settings.capacityOption.toUpperCase(),
        false,
      ),
      if (settings.menu) (ReadinessTarget.menu, strings.tabMenu, false),
    ];
    return SpringValue(
      value: ready ? 1 : 0,
      spring: SpringCurve.defaultEffects,
      builder: (context, amount, _) {
        final progress = amount.clamp(0.0, 1.0);
        final background = Color.lerp(
          groupItemColor(scheme),
          scheme.primaryContainer,
          progress,
        )!;
        final foreground = Color.lerp(
          scheme.onSurface,
          scheme.onPrimaryContainer,
          progress,
        )!;
        final baseChipFill = scheme.brightness == Brightness.dark
            ? scheme.surfaceContainerHighest
            : scheme.surfaceContainer;
        // Opaque roles only: on the ready primaryContainer card the chips
        // sit on the brightest neutral, like Gmail's chips on tonal cards.
        final chipFill = Color.lerp(
          baseChipFill,
          scheme.surfaceContainerLowest,
          progress,
        )!;
        return Container(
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
                    animateOnMount: false,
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
              // The checklist collapses smoothly once every requirement is met.
              AnimatedReveal(
                visible: !ready,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    const SizedBox(height: 14),
                    for (final (target, label, done) in checks)
                      _check(context, target, label, done, foreground),
                    AnimatedReveal(
                      visible: external,
                      child: _check(
                        context,
                        ReadinessTarget.externalDir,
                        strings.externalDir,
                        externalReady,
                        foreground,
                      ),
                    ),
                    AnimatedReveal(
                      visible: !validSampleRate,
                      child: _check(
                        context,
                        ReadinessTarget.sampleRate,
                        sampleRateIssue ?? strings.sampleRate,
                        false,
                        foreground,
                        error: true,
                      ),
                    ),
                    AnimatedReveal(
                      visible: !validBits,
                      child: _check(
                        context,
                        ReadinessTarget.bits,
                        bitsIssue ?? strings.bits,
                        false,
                        foreground,
                        error: true,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(height: 12),
              FadeThroughSwap(
                animateSize: true,
                enterOffset: const Offset(0, 4),
                child: SizedBox(
                  // Keep the same row while a custom byte count is edited.
                  key: ValueKey((
                    settings.audioMode,
                    external ? null : settings.sampleRate,
                    external ? null : settings.bits,
                    settings.capacityOption,
                    settings.menu,
                  )),
                  width: double.infinity,
                  child: Wrap(
                    spacing: 6,
                    runSpacing: 0,
                    children: [
                      for (final (target, label, invalid) in chips)
                        if (label.isNotEmpty)
                          _chip(
                            context,
                            target,
                            label,
                            invalid ? scheme.errorContainer : chipFill,
                            invalid ? scheme.onErrorContainer : foreground,
                          ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        );
      },
    );
  }

  Widget _check(
    BuildContext context,
    ReadinessTarget target,
    String label,
    bool done,
    Color foreground, {
    bool error = false,
  }) {
    final scheme = Theme.of(context).colorScheme;
    final theme = Theme.of(context);
    final textColor = error ? scheme.error : foreground;
    final stateTint = error ? scheme.error : scheme.primary;
    final iconColor = error
        ? scheme.error
        : (done ? scheme.primary : scheme.outline);
    final tap = onSelectTarget == null
        ? null
        : () {
            HapticFeedback.selectionClick();
            onSelectTarget!(target);
          };
    return Padding(
      padding: const EdgeInsets.only(top: 2),
      child: Semantics(
        container: true,
        button: tap != null,
        checked: done,
        child: Material(
          type: MaterialType.transparency,
          child: InkWell(
            key: ValueKey<String>('readiness-step-${target.name}'),
            borderRadius: BorderRadius.circular(14),
            splashColor: stateTint.withAlpha(26),
            hoverColor: stateTint.withAlpha(20),
            focusColor: stateTint.withAlpha(26),
            highlightColor: Colors.transparent,
            onTap: tap,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 48),
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 8,
                  vertical: 10,
                ),
                child: SpringValue(
                  value: done ? 1 : 0,
                  spring: SpringCurve.fastEffects,
                  child: FadeScaleSwitch(
                    child: Icon(
                      error
                          ? Icons.error_outline_rounded
                          : done
                          ? Icons.check_circle_rounded
                          : Icons.radio_button_unchecked_rounded,
                      key: ValueKey((error, done)),
                      size: 20,
                      color: iconColor,
                    ),
                  ),
                  builder: (context, value, icon) {
                    final progress = value.clamp(0.0, 1.0);
                    return Row(
                      children: <Widget>[
                        icon!,
                        const SizedBox(width: 10),
                        Expanded(
                          child: Text(
                            label,
                            style: theme.textTheme.bodyMedium?.copyWith(
                              color: textColor,
                              decoration: progress > 0
                                  ? TextDecoration.lineThrough
                                  : null,
                              decorationColor: foreground.withAlpha(
                                (128 * progress).round(),
                              ),
                            ),
                          ),
                        ),
                        if (onSelectTarget != null) ...<Widget>[
                          const SizedBox(width: 8),
                          Icon(
                            Icons.chevron_right_rounded,
                            size: 18,
                            color: error
                                ? scheme.error
                                : Color.lerp(
                                    scheme.primary,
                                    scheme.outline,
                                    progress,
                                  ),
                          ),
                        ],
                      ],
                    );
                  },
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  Widget _chip(
    BuildContext context,
    ReadinessTarget target,
    String label,
    Color fill,
    Color foreground,
  ) {
    final tap = onSelectTarget == null
        ? null
        : () {
            HapticFeedback.selectionClick();
            onSelectTarget!(target);
          };
    return _ReadinessChip(
      target: target,
      label: label,
      fill: fill,
      foreground: foreground,
      onTap: tap,
    );
  }

  String _modeLabel(String mode) {
    final strings = controller.strings;
    return switch (mode) {
      'lpcm' => strings.modeLpcm,
      'external' => strings.modeExternal,
      '' => '',
      _ when mode.startsWith('mlp') => strings.modeMlp,
      _ => mode,
    };
  }

  List<(ReadinessTarget, String, bool)> _formatChips(
    bool validSampleRate,
    bool validBits,
  ) {
    final settings = controller.settings;
    final rateIndex = settings.sampleRates.indexOf(settings.sampleRate);
    final bits = settings.bits.trim();
    final bitsIndex = settings.mlpBits.indexOf(bits);
    final bitsLabel = bitsIndex >= 0
        ? settings.bitDepthLabels[bitsIndex]
        : (bits.isEmpty ? '' : '$bits bit');
    return <(ReadinessTarget, String, bool)>[
      if (rateIndex >= 0)
        (
          ReadinessTarget.sampleRate,
          settings.sampleRateLabels[rateIndex],
          !validSampleRate,
        )
      else if (settings.sampleRate.trim().isNotEmpty)
        (
          ReadinessTarget.sampleRate,
          settings.sampleRate.trim(),
          !validSampleRate,
        ),
      if (bitsLabel.isNotEmpty) (ReadinessTarget.bits, bitsLabel, !validBits),
    ];
  }
}

class _ReadinessChip extends StatefulWidget {
  const _ReadinessChip({
    required this.target,
    required this.label,
    required this.fill,
    required this.foreground,
    required this.onTap,
  });

  final ReadinessTarget target;
  final String label;
  final Color fill;
  final Color foreground;
  final VoidCallback? onTap;

  @override
  State<_ReadinessChip> createState() => _ReadinessChipState();
}

class _ReadinessChipState extends State<_ReadinessChip> {
  bool _outerPressed = false;
  bool _inkPressed = false;

  bool get _pressed => _outerPressed || _inkPressed;

  @override
  void didUpdateWidget(_ReadinessChip oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.onTap == null) {
      _outerPressed = false;
      _inkPressed = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final interactive = widget.onTap != null;
    final reduced = reduceMotion(context);
    return Semantics(
      container: true,
      button: interactive,
      label: widget.label,
      onTap: widget.onTap,
      excludeSemantics: true,
      child: ConstrainedBox(
        constraints: const BoxConstraints(minWidth: 48, minHeight: 48),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: interactive
              ? (_) => setState(() => _outerPressed = true)
              : null,
          onTapUp: interactive
              ? (_) => setState(() => _outerPressed = false)
              : null,
          onTapCancel: interactive
              ? () => setState(() => _outerPressed = false)
              : null,
          onTap: widget.onTap,
          child: Center(
            widthFactor: 1,
            heightFactor: 1,
            child: SpringValue(
              value: _pressed && !reduced ? 0.94 : 1.0,
              spring: SpringCurve.fastSpatial,
              builder: (context, squish, child) => Transform.scale(
                scale: squish,
                transformHitTests: false,
                child: child,
              ),
              child: SpringValue(
                value: _pressed ? 8.0 : 18.0,
                spring: SpringCurve.fastSpatial,
                builder: (context, radius, child) {
                  final borderRadius = BorderRadius.circular(
                    radius.clamp(6.0, 24.0),
                  );
                  return Material(
                    color: widget.fill,
                    animationDuration: Duration.zero,
                    borderRadius: borderRadius,
                    clipBehavior: Clip.antiAlias,
                    child: InkWell(
                      key: ValueKey<String>(
                        'readiness-chip-${widget.target.name}',
                      ),
                      borderRadius: borderRadius,
                      splashColor: widget.foreground.withAlpha(26),
                      hoverColor: widget.foreground.withAlpha(20),
                      focusColor: widget.foreground.withAlpha(26),
                      highlightColor: Colors.transparent,
                      onHighlightChanged: interactive
                          ? (pressed) => setState(() => _inkPressed = pressed)
                          : null,
                      onTap: widget.onTap,
                      child: child,
                    ),
                  );
                },
                child: Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 12,
                    vertical: 8,
                  ),
                  child: Text(
                    widget.label,
                    style: theme.textTheme.labelMedium?.copyWith(
                      color: widget.foreground,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
