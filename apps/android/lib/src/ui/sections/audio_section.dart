import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import '../../services/platform_service.dart';
import '../../theme/app_theme.dart';
import '../formatting.dart';
import '../widgets/expressive.dart';
import '../widgets/motion.dart';

/// MLP / LPCM / import mode and the output format.
class AudioSection extends StatefulWidget {
  const AudioSection({super.key, required this.controller});

  final AppController controller;

  @override
  State<AudioSection> createState() => _AudioSectionState();
}

class _AudioSectionState extends State<AudioSection> {
  late bool _lastFormatLpcm;

  @override
  void initState() {
    super.initState();
    _lastFormatLpcm = widget.controller.settings.audioMode == 'lpcm';
  }

  Future<void> _pickDirectory(BuildContext context, String current) async {
    final controller = widget.controller;
    try {
      final DirectorySelection? picked = await controller.pickDirectory(
        current,
      );
      if (picked == null) {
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
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(error.toString())));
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
          MaterialShapes.clover4Leaf,
        ),
        _ when mode.startsWith('mlp') => (
          strings.modeMlp,
          strings.modeMlpDesc,
          Icons.compress_rounded,
          MaterialShapes.cookie9Sided,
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

    return PageColumn(
      children: <Widget>[
        GroupHeader(title: strings.sectionEncoding),
        LayoutBuilder(
          builder: (context, constraints) {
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
                      onSelected: () =>
                          controller.update(() => settings.audioMode = mode),
                    );
                  },
                ),
            ];
            if (constraints.maxWidth >= 700) {
              return IntrinsicHeight(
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
              );
            }
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                for (var index = 0; index < cards.length; index++) ...<Widget>[
                  if (index > 0) const SizedBox(height: 8),
                  cards[index],
                ],
              ],
            );
          },
        ),
        const SizedBox(height: 12),
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            AnimatedSize(
              duration: springDuration(context, SpringCurve.defaultEffects),
              curve: SpringCurve.defaultEffects,
              alignment: Alignment.topCenter,
              child: AnimatedSwitcher(
                duration: springDuration(context, SpringCurve.defaultEffects),
                switchInCurve: SpringCurve.defaultEffects,
                switchOutCurve: SpringCurve.fastEffects,
                layoutBuilder: (currentChild, previousChildren) => Stack(
                  alignment: Alignment.topCenter,
                  children: <Widget>[
                    ...previousChildren,
                    ?currentChild,
                  ],
                ),
                child: SizedBox(
                  key: ValueKey<String>(
                    imported ? 'external' : (lpcm ? 'lpcm' : 'mlp'),
                  ),
                  width: double.infinity,
                  child: NoteCard(
                    text: imported
                        ? strings.externalDirHelp
                        : (lpcm ? strings.lpcmNote : strings.mlpNote),
                  ),
                ),
              ),
            ),
            AnimatedReveal(
              visible: imported,
              child: Padding(
                padding: const EdgeInsets.only(top: 12),
                child: SettingsGroup(
                  children: <Widget>[
                    PathTile(
                      key: const ValueKey('external-folder'),
                      title: strings.externalDir,
                      value: settings.externalDir,
                      icon: Icons.folder_special_outlined,
                      chooseLabel: strings.choose,
                      emptyLabel: strings.notSelected,
                      browseTooltip: strings.browse,
                      required: true,
                      onBrowse: () =>
                          _pickDirectory(context, settings.externalDir),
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
                SettingTile(
                  icon: Icons.speed_rounded,
                  title: strings.sampleRate,
                  enabled: !imported,
                  below: ConnectedButtonGroup<String>(
                    key: const ValueKey('sample-rate-group'),
                    values: rates,
                    labels: rateLabels,
                    selected: settings.sampleRate,
                    minSegmentWidth: 84,
                    onSelected: imported
                        ? null
                        : (value) =>
                              controller.update(() => settings.sampleRate = value),
                  ),
                ),
                SettingTile(
                  icon: Icons.stacked_bar_chart_rounded,
                  title: strings.bits,
                  enabled: !imported,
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
              ],
            ),
            AnimatedReveal(
              visible: showDither,
              child: Padding(
                padding: const EdgeInsets.only(top: 2),
                child: Material(
                  color: groupItemColor(scheme),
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
