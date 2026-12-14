import 'package:flutter/rendering.dart' show OverflowBoxFit;
import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import '../../services/platform_service.dart';
import '../../theme/app_theme.dart';
import '../formatting.dart';
import '../widgets/expressive.dart';
import '../widgets/motion.dart';

enum AudioFocusTarget { audioMode, externalDir, sampleRate, bits }

/// MLP / LPCM / import mode and the output format.
class AudioSection extends StatefulWidget {
  const AudioSection({
    super.key,
    required this.controller,
    this.focusTarget,
    this.focusToken = 0,
  });

  final AppController controller;
  final AudioFocusTarget? focusTarget;
  final int focusToken;

  @override
  State<AudioSection> createState() => _AudioSectionState();
}

class _AudioSectionState extends State<AudioSection> {
  final GlobalKey _encodingGroupKey = GlobalKey();
  final GlobalKey _externalFolderKey = GlobalKey();
  final GlobalKey _sampleRateKey = GlobalKey();
  final GlobalKey _bitsKey = GlobalKey();
  late bool _lastFormatLpcm;
  int _activeFocusToken = 0;
  String? _focusedAudioMode;
  bool? _lastWideModes;
  bool _modeHighlightConsumed = false;

  @override
  void initState() {
    super.initState();
    _lastFormatLpcm = widget.controller.settings.audioMode == 'lpcm';
    _scheduleFocusIfNeeded();
  }

  @override
  void didUpdateWidget(covariant AudioSection oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.focusToken != oldWidget.focusToken ||
        widget.focusTarget != oldWidget.focusTarget) {
      _scheduleFocusIfNeeded();
    }
  }

  void _scheduleFocusIfNeeded() {
    final target = widget.focusTarget;
    if (target == null ||
        widget.focusToken <= 0 ||
        widget.focusToken == _activeFocusToken) {
      return;
    }
    _activeFocusToken = widget.focusToken;
    _modeHighlightConsumed = false;
    _focusedAudioMode = target == AudioFocusTarget.audioMode
        ? widget.controller.settings.audioMode
        : null;
    final key = switch (target) {
      AudioFocusTarget.audioMode => _encodingGroupKey,
      AudioFocusTarget.externalDir => _externalFolderKey,
      AudioFocusTarget.sampleRate => _sampleRateKey,
      AudioFocusTarget.bits => _bitsKey,
    };
    final alignment = target == AudioFocusTarget.audioMode ? 0.2 : 0.35;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      final ctx = key.currentContext;
      if (ctx != null) {
        Scrollable.ensureVisible(
          ctx,
          duration: springDuration(context, SpringCurve.defaultEffects) * 2,
          curve: SpringCurve.defaultEffects,
          alignment: alignment,
        );
      }
    });
  }

  Future<void> _pickDirectory(BuildContext context, String current) async {
    final controller = widget.controller;
    try {
      final DirectorySelection? picked = await controller.pickDirectory(
        current,
      );
      if (picked == null || picked.isEmpty) {
        return;
      }
      controller.update(() {
        controller.settings.externalDir = picked.displayPath;
        controller.settings.externalTreeUri = picked.treeUri;
        // Mirror on demand: see BasicsSection's source folder handling.
        controller.settings.externalStagingPath = '';
        controller.settings.externalMirrorDirty = true;
      });
    } catch (error) {
      if (!context.mounted) {
        return;
      }
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(error.toString())));
    }
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    final strings = controller.strings;
    final settings = controller.settings;
    final imported = settings.audioMode == 'external';
    final lpcm = settings.audioMode == 'lpcm';
    if (!imported) {
      _lastFormatLpcm = lpcm;
    }
    final useLpcmBits = imported ? _lastFormatLpcm : lpcm;
    final modes = withCurrent(settings.audioModes, settings.audioMode);

    (String, String, IconData, RoundedPolygon) describe(String mode) {
      return switch (mode) {
        'lpcm' => (
          strings.modeLpcm,
          strings.modeLpcmDesc,
          Icons.graphic_eq_rounded,
          MaterialShapes.sunny,
        ),
        'external' => (
          strings.modeExternal,
          strings.modeExternalDesc,
          Icons.drive_folder_upload_outlined,
          MaterialShapes.cookie9Sided,
        ),
        _ when mode.startsWith('mlp') => (
          strings.modeMlp,
          strings.modeMlpDesc,
          Icons.compress_rounded,
          MaterialShapes.clover4Leaf,
        ),
        // A loaded profile may hold a value outside the shared list; Rust
        // validation reports it when a task starts.
        _ => (mode, '', Icons.help_outline_rounded, MaterialShapes.gem),
      };
    }

    final bitValues = useLpcmBits ? settings.lpcmBits : settings.mlpBits;
    final bitLabels = useLpcmBits
        ? settings.lpcmBitDepthLabels
        : settings.bitDepthLabels;
    final rates = withCurrent(settings.sampleRates, settings.sampleRate);
    final rateLabels = withCurrent(
      settings.sampleRateLabels,
      settings.sampleRates.contains(settings.sampleRate)
          ? ''
          : settings.sampleRate,
    );
    final showDither = !imported && settings.bits == '16';
    final scheme = Theme.of(context).colorScheme;
    final sampleRateIssue = imported ? null : controller.sampleRateIssue;
    final bitsIssue = imported ? null : controller.bitsIssue;

    return PageColumn(
      children: <Widget>[
        GroupHeader(title: strings.sectionEncoding),
        KeyedSubtree(
          key: _encodingGroupKey,
          child: LayoutBuilder(
            builder: (context, constraints) {
              final wide = constraints.maxWidth >= 700;
              if (_lastWideModes != null && _lastWideModes != wide) {
                _modeHighlightConsumed = true;
              }
              _lastWideModes = wide;
              final cards = <Widget>[
                for (final mode in modes)
                  Builder(
                    builder: (context) {
                      final (title, description, icon, shape) = describe(mode);
                      return ChoiceCard(
                        key: ValueKey('mode-$mode'),
                        title: title,
                        description: description,
                        icon: icon,
                        selectedShape: shape,
                        selected: settings.audioMode == mode,
                        highlightPulse:
                            !_modeHighlightConsumed &&
                                widget.focusTarget ==
                                    AudioFocusTarget.audioMode &&
                                mode == _focusedAudioMode
                            ? _activeFocusToken
                            : 0,
                        highlightDelay: const Duration(milliseconds: 220),
                        onSelected: () =>
                            controller.update(() => settings.audioMode = mode),
                      );
                    },
                  ),
              ];
              final maxWidth = constraints.maxWidth.isFinite
                  ? constraints.maxWidth
                  : null;
              return FadeThroughSwap(
                animateSize: true,
                enterOffset: Offset.zero,
                child: wide
                    ? OverflowBox(
                        key: const ValueKey<bool>(true),
                        fit: OverflowBoxFit.deferToChild,
                        alignment: Alignment.topCenter,
                        minWidth: maxWidth,
                        maxWidth: maxWidth,
                        child: IntrinsicHeight(
                          child: Row(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: <Widget>[
                              for (
                                var index = 0;
                                index < cards.length;
                                index++
                              ) ...<Widget>[
                                if (index > 0) const SizedBox(width: 8),
                                Expanded(child: cards[index]),
                              ],
                            ],
                          ),
                        ),
                      )
                    : Column(
                        key: const ValueKey<bool>(false),
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: <Widget>[
                          for (
                            var index = 0;
                            index < cards.length;
                            index++
                          ) ...<Widget>[
                            if (index > 0) const SizedBox(height: 8),
                            cards[index],
                          ],
                        ],
                      ),
              );
            },
          ),
        ),
        const SizedBox(height: 12),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            NoteCard(
              key: const ValueKey<String>('audio-mode-note'),
              text: imported
                  ? strings.externalDirHelp
                  : (lpcm ? strings.lpcmNote : strings.mlpNote),
              animateText: true,
            ),
            AnimatedReveal(
              visible: imported,
              child: Padding(
                padding: const EdgeInsets.only(top: 12),
                child: SettingsGroup(
                  children: <Widget>[
                    KeyedSubtree(
                      key: _externalFolderKey,
                      child: PathTile(
                        key: const ValueKey('external-folder'),
                        title: strings.externalDir,
                        value: settings.externalDir,
                        icon: Icons.folder_special_outlined,
                        chooseLabel: strings.choose,
                        emptyLabel: strings.notSelected,
                        browseTooltip: strings.browse,
                        required: true,
                        highlightPulse:
                            widget.focusTarget == AudioFocusTarget.externalDir
                            ? _activeFocusToken
                            : 0,
                        highlightDelay: const Duration(milliseconds: 220),
                        onBrowse: () =>
                            _pickDirectory(context, settings.externalDir),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
        groupGap,
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            SettingsGroup(
              title: strings.sectionFormat,
              bottomConnected: showDither,
              children: <Widget>[
                KeyedSubtree(
                  key: _sampleRateKey,
                  child: SettingTile(
                    key: const ValueKey<String>('sample-rate-tile'),
                    icon: Icons.speed_rounded,
                    title: strings.sampleRate,
                    subtitle: sampleRateIssue,
                    subtitleColor: sampleRateIssue == null
                        ? null
                        : scheme.error,
                    enabled: !imported,
                    dimBelow: false,
                    highlightPulse:
                        widget.focusTarget == AudioFocusTarget.sampleRate
                        ? _activeFocusToken
                        : 0,
                    highlightDelay: const Duration(milliseconds: 220),
                    below: ConnectedButtonGroup<String>(
                      key: const ValueKey('sample-rate-group'),
                      values: rates,
                      labels: rateLabels,
                      selected: settings.sampleRate,
                      minSegmentWidth: 84,
                      onSelected: imported
                          ? null
                          : (value) => controller.update(
                              () => settings.sampleRate = value,
                            ),
                    ),
                  ),
                ),
                KeyedSubtree(
                  key: _bitsKey,
                  child: SettingTile(
                    key: const ValueKey<String>('bits-tile'),
                    icon: Icons.stacked_bar_chart_rounded,
                    title: strings.bits,
                    subtitle: bitsIssue,
                    subtitleColor: bitsIssue == null ? null : scheme.error,
                    enabled: !imported,
                    dimBelow: false,
                    highlightPulse: widget.focusTarget == AudioFocusTarget.bits
                        ? _activeFocusToken
                        : 0,
                    highlightDelay: const Duration(milliseconds: 220),
                    // Only the shared allowed set is offered. An out-of-set value
                    // (e.g. 20-bit LPCM from an imported profile) stays in settings
                    // for the Rust invalid_bits rejection instead of being silently
                    // rewritten.
                    below: ConnectedButtonGroup<String>(
                      key: const ValueKey('bits-group'),
                      values: bitValues,
                      labels: bitLabels,
                      selected: settings.bits,
                      onSelected: imported
                          ? null
                          : (value) =>
                                controller.update(() => settings.bits = value),
                    ),
                  ),
                ),
              ],
            ),
            AnimatedReveal(
              visible: showDither,
              child: Padding(
                padding: const EdgeInsets.only(top: 2),
                child: Material(
                  color: groupItemColor(scheme),
                  animationDuration: Duration.zero,
                  shape: const RoundedRectangleBorder(
                    borderRadius: BorderRadius.vertical(
                      top: Radius.circular(SettingsGroup.innerRadius),
                      bottom: Radius.circular(SettingsGroup.outerRadius),
                    ),
                  ),
                  clipBehavior: Clip.antiAlias,
                  child: SwitchTile(
                    icon: Icons.blur_on_rounded,
                    title: strings.dither16,
                    subtitle: strings.ditherHint,
                    value: settings.dither16,
                    onChanged: (value) =>
                        controller.update(() => settings.dither16 = value),
                  ),
                ),
              ),
            ),
          ],
        ),
      ],
    );
  }
}
