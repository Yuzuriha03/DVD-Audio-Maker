import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import '../../theme/app_theme.dart';
import '../formatting.dart';
import '../widgets/expressive.dart';
import '../widgets/motion.dart';

/// Disc menu, cover and video standard settings.
class MenuSection extends StatefulWidget {
  const MenuSection({
    super.key,
    required this.controller,
    this.focusMenuToken = 0,
  });

  final AppController controller;
  final int focusMenuToken;

  @override
  State<MenuSection> createState() => _MenuSectionState();
}

class _MenuSectionState extends State<MenuSection> {
  final GlobalKey _menuSwitchKey = GlobalKey();

  @override
  void initState() {
    super.initState();
    if (widget.focusMenuToken > 0) {
      _focusMenuSwitch();
    }
  }

  @override
  void didUpdateWidget(covariant MenuSection oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.focusMenuToken != oldWidget.focusMenuToken &&
        widget.focusMenuToken > 0) {
      _focusMenuSwitch();
    }
  }

  void _focusMenuSwitch() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) {
        return;
      }
      final ctx = _menuSwitchKey.currentContext;
      if (ctx != null) {
        Scrollable.ensureVisible(
          ctx,
          duration: springDuration(context, SpringCurve.defaultEffects) * 2,
          curve: SpringCurve.defaultEffects,
          alignment: 0.35,
        );
      }
    });
  }

  Future<void> _pickFont(
    BuildContext context,
    ValueChanged<String> apply,
  ) async {
    try {
      final picked = await widget.controller.pickFont();
      if (picked != null) {
        apply(picked);
      }
    } catch (error) {
      if (context.mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(error.toString())));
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
    final strings = widget.controller.strings;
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
    final controller = widget.controller;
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
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            SettingsGroup(
              title: strings.sectionDiscMenu,
              bottomConnected: settings.menu,
              children: <Widget>[
                KeyedSubtree(
                  key: _menuSwitchKey,
                  child: SwitchTile(
                    key: const ValueKey('menu-switch'),
                    icon: Icons.grid_view_rounded,
                    title: strings.makeMenu,
                    subtitle: strings.menuHint,
                    value: settings.menu,
                    highlightPulse: widget.focusMenuToken,
                    highlightDelay: const Duration(milliseconds: 220),
                    onChanged: (value) =>
                        controller.update(() => settings.menu = value),
                  ),
                ),
              ],
            ),
            AnimatedReveal(
              visible: settings.menu,
              child: Padding(
                padding: const EdgeInsets.only(top: 2),
                child: SettingsGroup(
                  topConnected: true,
                  children: <Widget>[
                    SwitchTile(
                      icon: Icons.image_outlined,
                      title: strings.menuStills,
                      subtitle: strings.stillsHint,
                      value: settings.stills,
                      onChanged: (value) =>
                          controller.update(() => settings.stills = value),
                    ),
                    LayoutBuilder(
                      builder: (context, constraints) {
                        final textScale =
                            MediaQuery.textScalerOf(context).scale(16) / 16;
                        final compact =
                            constraints.maxWidth <
                            420 + 60 * (textScale - 1).clamp(0.0, 1.0);
                        final stepper = NumberStepper(
                          value: settings.tracksPerPage,
                          min: settings.catalog.tracksPerPageRange.min,
                          max: settings.catalog.tracksPerPageRange.max,
                          decreaseTooltip: strings.decrease,
                          increaseTooltip: strings.increase,
                          onChanged: (value) => controller.update(
                            () => settings.tracksPerPage = value,
                          ),
                        );
                        return SettingTile(
                          icon: Icons.format_list_numbered_rounded,
                          title: strings.tracksPerPage,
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
                      trailing: Text(
                        '${settings.coverDimValue}%',
                        style: theme.textTheme.titleMedium?.copyWith(
                          color: theme.colorScheme.primary,
                          fontFeatures: const <FontFeature>[
                            FontFeature.tabularFigures(),
                          ],
                        ),
                      ),
                      below: Slider(
                        value: settings.coverDimValue.toDouble(),
                        min: settings.catalog.coverDimRange.min.toDouble(),
                        max: settings.catalog.coverDimRange.max.toDouble(),
                        divisions:
                            settings.catalog.coverDimRange.max -
                            settings.catalog.coverDimRange.min,
                        label: '${settings.coverDimValue}%',
                        semanticFormatterCallback: (value) =>
                            '${value.round()}%',
                        onChanged: (value) => controller.update(
                          () => settings.coverDim = value.round().toString(),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ],
        ),
        AnimatedReveal(
          visible: settings.menu && settings.advanced,
          child: Padding(
            padding: const EdgeInsets.only(top: 24),
            child: SettingsGroup(
              title: strings.sectionFonts,
              children: <Widget>[
                _fontTile(
                  context,
                  'sc',
                  strings.fontSc,
                  settings.fontSc,
                  (value) => controller.update(() => settings.fontSc = value),
                ),
                _fontTile(
                  context,
                  'jp',
                  strings.fontJp,
                  settings.fontJp,
                  (value) => controller.update(() => settings.fontJp = value),
                ),
                _fontTile(
                  context,
                  'kr',
                  strings.fontKr,
                  settings.fontKr,
                  (value) => controller.update(() => settings.fontKr = value),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
