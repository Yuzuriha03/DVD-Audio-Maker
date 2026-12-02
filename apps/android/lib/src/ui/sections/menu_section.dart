import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import '../../theme/app_theme.dart';
import '../formatting.dart';
import '../widgets/expressive.dart';
import '../widgets/motion.dart';

/// Disc menu, cover and video standard settings.
class MenuSection extends StatelessWidget {
  const MenuSection({super.key, required this.controller});

  final AppController controller;

  Future<void> _pickFont(
    BuildContext context,
    ValueChanged<String> apply,
  ) async {
    try {
      final picked = await controller.pickFont();
      if (picked != null) {
        apply(picked);
      }
    } catch (error) {
      if (context.mounted) {
        ScaffoldMessenger.of(
          context,
        ).showSnackBar(SnackBar(content: Text(error.toString())));
      }
    }
  }

  Widget _fontTile(
    BuildContext context,
    String keyName,
    String label,
    String value,
    ValueChanged<String> apply,
  ) {
    final strings = controller.strings;
    return PathTile(
      key: ValueKey('font-$keyName'),
      title: label,
      value: value,
      icon: Icons.font_download_outlined,
      chooseLabel: strings.choose,
      emptyLabel: strings.fontHelp,
      browseTooltip: strings.browse,
      clearTooltip: strings.clear,
      onBrowse: () => _pickFont(context, apply),
      onClear: () => apply(''),
    );
  }

  @override
  Widget build(BuildContext context) {
    final strings = controller.strings;
    final settings = controller.settings;
    final theme = Theme.of(context);
    final norms = withCurrent(settings.videoStandards, settings.norm);
    final normLabels = <String>[
      for (final norm in norms)
        switch (norm) {
          'pal' => strings.normPal,
          'secam' => strings.normSecam,
          'ntsc' => strings.normNtsc,
          _ => norm,
        },
    ];
    return PageColumn(
      children: <Widget>[
        SettingsGroup(
          title: strings.sectionDiscMenu,
          children: <Widget>[
            SwitchTile(
              key: const ValueKey('menu-switch'),
              icon: Icons.grid_view_rounded,
              title: strings.makeMenu,
              subtitle: strings.menuHint,
              value: settings.menu,
              onChanged: (value) =>
                  controller.update(() => settings.menu = value),
            ),
            if (settings.menu) ...<Widget>[
              SwitchTile(
                icon: Icons.image_outlined,
                title: strings.menuStills,
                subtitle: strings.stillsHint,
                value: settings.stills,
                onChanged: (value) =>
                    controller.update(() => settings.stills = value),
              ),
              SettingTile(
                icon: Icons.format_list_numbered_rounded,
                title: strings.tracksPerPage,
                trailing: NumberStepper(
                  value: settings.tracksPerPage,
                  min: 1,
                  max: 32,
                  decreaseTooltip: strings.decrease,
                  increaseTooltip: strings.increase,
                  onChanged: (value) =>
                      controller.update(() => settings.tracksPerPage = value),
                ),
              ),
              SettingTile(
                icon: Icons.tv_rounded,
                title: strings.norm,
                below: ConnectedButtonGroup<String>(
                  key: const ValueKey('norm-group'),
                  values: norms,
                  labels: normLabels,
                  selected: settings.norm,
                  onSelected: (value) =>
                      controller.update(() => settings.norm = value),
                ),
              ),
              SettingTile(
                icon: Icons.contrast_rounded,
                title: strings.coverDim,
                subtitle: strings.coverDimHint,
                trailing: AnimatedSwitcher(
                  duration: springDuration(context, SpringCurve.fastSpatial),
                  switchInCurve: SpringCurve.fastSpatial,
                  reverseDuration: springDuration(
                    context,
                    SpringCurve.fastEffects,
                  ),
                  transitionBuilder: (child, animation) =>
                      ScaleTransition(scale: animation, child: child),
                  child: Text(
                    '${settings.coverDimValue}%',
                    key: ValueKey<int>(settings.coverDimValue),
                    style: theme.textTheme.titleMedium?.copyWith(
                      color: theme.colorScheme.primary,
                      fontFeatures: const <FontFeature>[
                        FontFeature.tabularFigures(),
                      ],
                    ),
                  ),
                ),
                below: Slider(
                  value: settings.coverDimValue.toDouble(),
                  min: 0,
                  max: 100,
                  label: '${settings.coverDimValue}%',
                  semanticFormatterCallback: (value) => '${value.round()}%',
                  onChanged: (value) => controller.update(
                    () => settings.coverDim = value.round().toString(),
                  ),
                ),
              ),
            ],
          ],
        ),
        AnimatedSize(
          duration: springDuration(context, SpringCurve.defaultSpatial),
          curve: SpringCurve.defaultSpatial,
          alignment: Alignment.topCenter,
          child: settings.menu && settings.advanced
              ? Padding(
                  padding: const EdgeInsets.only(top: 24),
                  child: SettingsGroup(
                    title: strings.sectionFonts,
                    children: <Widget>[
                      _fontTile(
                        context,
                        'sc',
                        strings.fontSc,
                        settings.fontSc,
                        (value) =>
                            controller.update(() => settings.fontSc = value),
                      ),
                      _fontTile(
                        context,
                        'jp',
                        strings.fontJp,
                        settings.fontJp,
                        (value) =>
                            controller.update(() => settings.fontJp = value),
                      ),
                      _fontTile(
                        context,
                        'kr',
                        strings.fontKr,
                        settings.fontKr,
                        (value) =>
                            controller.update(() => settings.fontKr = value),
                      ),
                    ],
                  ),
                )
              : const SizedBox(width: double.infinity),
        ),
      ],
    );
  }
}
