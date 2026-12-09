import 'dart:math' as math;

import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'common.dart';
import 'motion.dart';

/// Color of a list item inside a [SettingsGroup]. Items sit one step above
/// the page background so groups read as stacked cards.
Color groupItemColor(ColorScheme scheme) => scheme.brightness == Brightness.dark
    ? scheme.surfaceContainerHigh
    : scheme.surfaceBright;

/// Material 3 Expressive segmented list: items stacked with small gaps, the
/// outer corners large and the inner corners small, as in Android 16 settings.
class SettingsGroup extends StatelessWidget {
  const SettingsGroup({
    super.key,
    this.title,
    required this.children,
    this.trailing,
    this.topConnected = false,
    this.bottomConnected = false,
  });

  final String? title;
  final List<Widget> children;
  final Widget? trailing;
  final bool topConnected;
  final bool bottomConnected;

  static const double outerRadius = 24;
  static const double innerRadius = 6;

  static BorderRadius radiusFor(
    int index,
    int count, {
    bool topConnected = false,
    bool bottomConnected = false,
  }) {
    const outer = Radius.circular(outerRadius);
    const inner = Radius.circular(innerRadius);
    final top = index == 0 && !topConnected ? outer : inner;
    final bottom = index == count - 1 && !bottomConnected ? outer : inner;
    return BorderRadius.vertical(top: top, bottom: bottom);
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final heading = title;
    final lastIndex = children.length - 1;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        if (heading != null) GroupHeader(title: heading, trailing: trailing),
        for (var index = 0; index < children.length; index++)
          Padding(
            padding: EdgeInsets.only(top: index == 0 ? 0 : 2),
            child: index == lastIndex
                ? SpringValue(
                    value: bottomConnected ? innerRadius : outerRadius,
                    spring: SpringCurve.fastSpatial,
                    builder: (context, bottomRadius, child) {
                      final topRadius = index == 0 && !topConnected
                          ? outerRadius
                          : innerRadius;
                      return Material(
                        color: groupItemColor(scheme),
                        shape: RoundedRectangleBorder(
                          borderRadius: BorderRadius.vertical(
                            top: Radius.circular(topRadius),
                            bottom: Radius.circular(
                              math.max(0.0, bottomRadius),
                            ),
                          ),
                        ),
                        clipBehavior: Clip.antiAlias,
                        child: child,
                      );
                    },
                    child: children[index],
                  )
                : Material(
                    color: groupItemColor(scheme),
                    shape: RoundedRectangleBorder(
                      borderRadius: radiusFor(
                        index,
                        children.length,
                        topConnected: topConnected,
                        bottomConnected: bottomConnected,
                      ),
                    ),
                    clipBehavior: Clip.antiAlias,
                    child: children[index],
                  ),
          ),
      ],
    );
  }
}

/// Section heading above a group of items.
class GroupHeader extends StatelessWidget {
  const GroupHeader({super.key, required this.title, this.trailing});

  final String title;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    return Padding(
      padding: const EdgeInsets.fromLTRB(16, 4, 8, 10),
      child: Row(
        children: <Widget>[
          Expanded(
            child: Semantics(
              header: true,
              child: Text(
                title,
                style: theme.textTheme.titleSmall?.copyWith(
                  color: theme.colorScheme.primary,
                ),
              ),
            ),
          ),
          ?trailing,
        ],
      ),
    );
  }
}

/// Leading icon drawn inside a Material shape.
class ShapeIcon extends StatelessWidget {
  const ShapeIcon({
    super.key,
    required this.icon,
    this.size = 40,
    this.iconSize,
    this.shape,
    this.background,
    this.foreground,
  });

  final IconData icon;
  final double size;
  final double? iconSize;
  final RoundedPolygon? shape;
  final Color? background;
  final Color? foreground;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // Shape morphs use an effects spring: a morph past its target would
    // distort the outline, so only the scale bounce (SpringBounce) overshoots.
    return AnimatedContainer(
      duration: springDuration(context, SpringCurve.defaultEffects) * 1.4,
      curve: SpringCurve.defaultEffects,
      width: size,
      height: size,
      decoration: ShapeDecoration(
        shape: MaterialShapeBorder(shape: shape ?? MaterialShapes.circle),
        color: background ?? scheme.secondaryContainer,
      ),
      child: Center(
        child: Icon(
          icon,
          size: iconSize ?? size * 0.5,
          color: foreground ?? scheme.onSecondaryContainer,
        ),
      ),
    );
  }
}

/// One row of a [SettingsGroup]: icon, title, supporting text and an optional
/// trailing control. [below] holds wide controls such as button groups,
/// sliders or text fields under the text.
class SettingTile extends StatelessWidget {
  const SettingTile({
    super.key,
    required this.title,
    this.subtitle,
    this.icon,
    this.trailing,
    this.below,
    this.onTap,
    this.enabled = true,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
    this.subtitleColor,
    this.semanticsLabel,
  });

  final String title;
  final String? subtitle;
  final IconData? icon;
  final Widget? trailing;
  final Widget? below;
  final VoidCallback? onTap;
  final bool enabled;
  final int highlightPulse;
  final Duration highlightDelay;
  final Color? subtitleColor;
  final String? semanticsLabel;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final disabledAlpha = enabled ? 255 : 97;
    final leading = icon;
    final note = subtitle;
    final content = Padding(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Row(
            children: <Widget>[
              if (leading != null) ...<Widget>[
                AnimatedOpacity(
                  duration: springDuration(context, SpringCurve.defaultEffects),
                  curve: SpringCurve.defaultEffects,
                  opacity: enabled ? 1 : 0.38,
                  child: SpringBounce(
                    trigger: highlightPulse,
                    from: highlightPulse > 0 ? 0.82 : 1.0,
                    child: ShapeIcon(icon: leading),
                  ),
                ),
                const SizedBox(width: 16),
              ],
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    AnimatedDefaultTextStyle(
                      duration: springDuration(
                        context,
                        SpringCurve.defaultEffects,
                      ),
                      curve: SpringCurve.defaultEffects,
                      style: (theme.textTheme.bodyLarge ?? const TextStyle())
                          .copyWith(
                            fontWeight: FontWeight.w500,
                            color: scheme.onSurface.withAlpha(disabledAlpha),
                          ),
                      child: Text(title),
                    ),
                    if (note != null && note.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(top: 2),
                        child: AnimatedDefaultTextStyle(
                          duration: springDuration(
                            context,
                            SpringCurve.defaultEffects,
                          ),
                          curve: SpringCurve.defaultEffects,
                          style:
                              (theme.textTheme.bodyMedium ?? const TextStyle())
                                  .copyWith(
                                    color:
                                        (subtitleColor ??
                                                scheme.onSurfaceVariant)
                                            .withAlpha(disabledAlpha),
                                  ),
                          child: Text(note),
                        ),
                      ),
                  ],
                ),
              ),
              if (trailing != null) ...<Widget>[
                const SizedBox(width: 12),
                trailing!,
              ],
            ],
          ),
          if (below != null)
            Padding(
              padding: EdgeInsets.only(top: 14, left: leading == null ? 0 : 56),
              child: below,
            ),
        ],
      ),
    );
    final tappable = onTap != null && enabled;
    return Semantics(
      label: semanticsLabel,
      button: tappable,
      enabled: enabled,
      child: InkWell(
        onTap: tappable ? onTap : null,
        child: HighlightPulse(
          pulse: highlightPulse,
          delay: highlightDelay,
          color: scheme.primary,
          child: content,
        ),
      ),
    );
  }
}

/// Switch row; the whole tile toggles the value.
class SwitchTile extends StatelessWidget {
  const SwitchTile({
    super.key,
    required this.title,
    required this.value,
    required this.onChanged,
    this.subtitle,
    this.icon,
    this.enabled = true,
    this.switchKey,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
  });

  final String title;
  final String? subtitle;
  final IconData? icon;
  final bool value;
  final ValueChanged<bool> onChanged;
  final bool enabled;
  final Key? switchKey;
  final int highlightPulse;
  final Duration highlightDelay;

  void _toggle(bool next) {
    HapticFeedback.selectionClick();
    onChanged(next);
  }

  @override
  Widget build(BuildContext context) {
    return MergeSemantics(
      child: SettingTile(
        title: title,
        subtitle: subtitle,
        icon: icon,
        enabled: enabled,
        highlightPulse: highlightPulse,
        highlightDelay: highlightDelay,
        onTap: enabled ? () => _toggle(!value) : null,
        trailing: Switch(
          key: switchKey,
          value: value,
          onChanged: enabled ? _toggle : null,
        ),
      ),
    );
  }
}

/// Folder or file selection row. An empty value shows a prominent "Choose"
/// button; a chosen path is shown in full with a change action.
class PathTile extends StatelessWidget {
  const PathTile({
    super.key,
    required this.title,
    required this.value,
    required this.onBrowse,
    required this.chooseLabel,
    required this.emptyLabel,
    required this.browseTooltip,
    this.icon = Icons.folder_outlined,
    this.onClear,
    this.clearTooltip,
    this.enabled = true,
    this.required = false,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
  });

  final String title;
  final String value;
  final VoidCallback onBrowse;
  final String chooseLabel;
  final String emptyLabel;
  final String browseTooltip;
  final IconData icon;
  final VoidCallback? onClear;
  final String? clearTooltip;
  final bool enabled;

  /// Highlights an empty value as something to fix before building.
  final bool required;
  final int highlightPulse;
  final Duration highlightDelay;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final empty = value.trim().isEmpty;
    final Widget trailing;
    if (empty) {
      trailing = FilledButton.tonal(
        onPressed: enabled ? onBrowse : null,
        child: Text(chooseLabel),
      );
    } else if (onClear != null) {
      trailing = IconButton(
        tooltip: clearTooltip,
        onPressed: enabled ? onClear : null,
        icon: const Icon(Icons.close_rounded),
      );
    } else {
      trailing = IconButton(
        tooltip: browseTooltip,
        onPressed: enabled ? onBrowse : null,
        icon: const Icon(Icons.edit_outlined),
      );
    }
    return SettingTile(
      title: title,
      subtitle: empty ? emptyLabel : value,
      subtitleColor: empty && required ? scheme.error : null,
      icon: icon,
      enabled: enabled,
      highlightPulse: highlightPulse,
      highlightDelay: highlightDelay,
      onTap: onBrowse,
      trailing: trailing,
    );
  }
}

/// Material 3 Expressive connected button group with single selection.
///
/// Motion follows the Expressive spec: the pressed button widens while its
/// neighbors give way, and the selected button's inner corners morph to a
/// full pill, both on fast spatial springs. Options that do not fit on one
/// row fall back to an even grid of standalone pills.
class ConnectedButtonGroup<T> extends StatefulWidget {
  const ConnectedButtonGroup({
    super.key,
    required this.values,
    required this.labels,
    required this.selected,
    required this.onSelected,
    this.icons,
    this.minSegmentWidth = 72,
  }) : assert(values.length == labels.length),
       assert(icons == null || icons.length == values.length);

  final List<T> values;
  final List<String> labels;
  final T? selected;

  /// Null disables the group.
  final ValueChanged<T>? onSelected;
  final List<IconData?>? icons;
  final double minSegmentWidth;

  @override
  State<ConnectedButtonGroup<T>> createState() =>
      _ConnectedButtonGroupState<T>();
}

class _SegmentEntry<T> {
  _SegmentEntry({
    required this.value,
    required this.label,
    required this.icon,
    required this.controller,
  }) : presence = CurvedAnimation(
         parent: controller,
         curve: SpringCurve.fastSpatial,
         reverseCurve: SpringCurve.defaultEffects.flipped,
       ),
       opacity = CurvedAnimation(
         parent: controller,
         curve: SpringCurve.fastEffects,
         reverseCurve: SpringCurve.defaultEffects.flipped,
       );

  final T value;
  String label;
  IconData? icon;
  final AnimationController controller;
  final CurvedAnimation presence;
  final CurvedAnimation opacity;
  bool exiting = false;
  bool disposed = false;

  void dispose() {
    if (disposed) {
      return;
    }
    disposed = true;
    presence.dispose();
    opacity.dispose();
    controller.dispose();
  }
}

class _ConnectedButtonGroupState<T> extends State<ConnectedButtonGroup<T>>
    with TickerProviderStateMixin {
  final List<_SegmentEntry<T>> _entries = <_SegmentEntry<T>>[];
  final List<_SegmentEntry<T>> _disposing = <_SegmentEntry<T>>[];
  T? _pressedValue;
  T? _lastPressedValue;
  bool _reducedMotion = false;
  bool _disposeScheduled = false;

  /// Share of the row the pressed button grows by.
  static const double _pressGrowth = 0.15;

  @override
  void initState() {
    super.initState();
    for (var i = 0; i < widget.values.length; i++) {
      _entries.add(
        _createEntry(
          widget.values[i],
          widget.labels[i],
          widget.icons?[i],
          initialValue: 1.0,
        ),
      );
    }
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _reducedMotion = reduceMotion(context);
  }

  _SegmentEntry<T> _createEntry(
    T value,
    String label,
    IconData? icon, {
    required double initialValue,
  }) {
    final controller = AnimationController(
      vsync: this,
      duration: _reducedMotion
          ? Duration.zero
          : SpringCurve.fastSpatial.duration,
      reverseDuration: _reducedMotion
          ? Duration.zero
          : SpringCurve.defaultEffects.duration,
      value: initialValue,
    );
    final entry = _SegmentEntry<T>(
      value: value,
      label: label,
      icon: icon,
      controller: controller,
    );
    controller.addStatusListener((status) {
      if (status == AnimationStatus.dismissed && entry.exiting && mounted) {
        setState(() {
          _entries.remove(entry);
        });
        _scheduleDispose(entry);
      }
    });
    return entry;
  }

  void _startExit(_SegmentEntry<T> entry) {
    entry.exiting = true;
    entry.controller.reverseDuration = _reducedMotion
        ? Duration.zero
        : SpringCurve.defaultEffects.duration;
    entry.controller.reverse();
  }

  void _scheduleDispose(_SegmentEntry<T> entry) {
    _disposing.add(entry);
    if (_disposeScheduled) {
      return;
    }
    _disposeScheduled = true;
    SchedulerBinding.instance.addPostFrameCallback((_) {
      _disposeScheduled = false;
      for (final item in _disposing) {
        item.dispose();
      }
      _disposing.clear();
    });
  }

  @override
  void didUpdateWidget(covariant ConnectedButtonGroup<T> oldWidget) {
    super.didUpdateWidget(oldWidget);
    final nextSet = widget.values.toSet();
    if (_pressedValue != null && !nextSet.contains(_pressedValue)) {
      _pressedValue = null;
    }
    if (_lastPressedValue != null && !nextSet.contains(_lastPressedValue)) {
      _lastPressedValue = null;
    }

    final oldByValue = <T, _SegmentEntry<T>>{
      for (final entry in _entries) entry.value: entry,
    };
    final afterRemoved = <T?, List<_SegmentEntry<T>>>{};
    T? anchor;
    for (final entry in _entries) {
      if (nextSet.contains(entry.value)) {
        anchor = entry.value;
      } else if (!_reducedMotion) {
        afterRemoved
            .putIfAbsent(anchor, () => <_SegmentEntry<T>>[])
            .add(entry);
      } else {
        _scheduleDispose(entry);
      }
    }

    final updated = <_SegmentEntry<T>>[];
    for (final leading in afterRemoved[null] ?? <_SegmentEntry<T>>[]) {
      _startExit(leading);
      updated.add(leading);
    }

    for (var i = 0; i < widget.values.length; i++) {
      final value = widget.values[i];
      final label = widget.labels[i];
      final icon = widget.icons?[i];
      final existing = oldByValue[value];
      final _SegmentEntry<T> entry;
      if (existing != null) {
        existing.label = label;
        existing.icon = icon;
        existing.exiting = false;
        existing.controller.duration = _reducedMotion
            ? Duration.zero
            : SpringCurve.fastSpatial.duration;
        if (!existing.controller.isCompleted) {
          existing.controller.forward();
        }
        entry = existing;
      } else {
        entry = _createEntry(
          value,
          label,
          icon,
          initialValue: _reducedMotion ? 1.0 : 0.0,
        );
        if (!_reducedMotion) {
          entry.controller.forward();
        }
      }
      updated.add(entry);
      final trailing = afterRemoved[value];
      if (trailing != null) {
        for (final removed in trailing) {
          _startExit(removed);
          updated.add(removed);
        }
      }
    }

    _entries
      ..clear()
      ..addAll(updated);
  }

  @override
  void dispose() {
    for (final entry in _entries) {
      entry.dispose();
    }
    for (final entry in _disposing) {
      entry.dispose();
    }
    _entries.clear();
    _disposing.clear();
    super.dispose();
  }

  void _select(T value) {
    final callback = widget.onSelected;
    if (callback == null || value == widget.selected) {
      return;
    }
    HapticFeedback.selectionClick();
    callback(value);
  }

  Widget _segment(_SegmentEntry<T> entry, _SegmentPosition position) {
    final value = entry.value;
    final interactive = widget.onSelected != null && !entry.exiting;
    return _Segment(
      key: ValueKey<T>(value),
      label: entry.label,
      icon: entry.icon,
      selected: value == widget.selected,
      position: position,
      pressed: _pressedValue == value && !entry.exiting,
      onPressedChanged: !interactive
          ? null
          : (pressed) => setState(() {
              if (pressed) {
                _pressedValue = value;
                _lastPressedValue = value;
              } else if (_pressedValue == value) {
                _pressedValue = null;
              }
            }),
      onPressed: !interactive ? null : () => _select(value),
    );
  }

  _SegmentPosition _positionFor(int index, int count) {
    if (count <= 1) {
      return _SegmentPosition.alone;
    }
    if (index == 0) {
      return _SegmentPosition.first;
    }
    if (index == count - 1) {
      return _SegmentPosition.last;
    }
    return _SegmentPosition.middle;
  }

  @override
  Widget build(BuildContext context) {
    final activeEntries = _entries
        .where((entry) => !entry.exiting)
        .toList(growable: false);
    final activeCount = activeEntries.length;
    final minWidth = widget.minSegmentWidth;
    return LayoutBuilder(
      builder: (context, constraints) {
        final fits =
            !constraints.hasBoundedWidth ||
            constraints.maxWidth >=
                activeCount * minWidth + math.max(0, activeCount - 1) * 2;
        if (!fits) {
          // Even grid of standalone pills, so long option lists such as the
          // six sample rates stay compact on phones.
          final perRow = math.max(
            1,
            ((constraints.maxWidth + 8) / (minWidth + 8)).floor(),
          );
          return Column(
            children: <Widget>[
              for (
                var start = 0;
                start < activeCount;
                start += perRow
              ) ...<Widget>[
                if (start > 0) const SizedBox(height: 8),
                Row(
                  children: <Widget>[
                    for (var column = 0; column < perRow; column++) ...<Widget>[
                      if (column > 0) const SizedBox(width: 8),
                      Expanded(
                        child: start + column < activeCount
                            ? _segment(
                                activeEntries[start + column],
                                _SegmentPosition.alone,
                              )
                            : const SizedBox.shrink(),
                      ),
                    ],
                  ],
                ),
              ],
            ],
          );
        }

        if (!constraints.hasBoundedWidth) {
          return SizedBox(
            height: _SegmentState.height,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                for (var i = 0; i < activeCount; i++) ...<Widget>[
                  if (i > 0) const SizedBox(width: 2),
                  _segment(activeEntries[i], _positionFor(i, activeCount)),
                ],
              ],
            ),
          );
        }

        return AnimatedBuilder(
          animation: Listenable.merge(<Listenable>[
            for (final entry in _entries) entry.controller,
          ]),
          builder: (context, _) => SpringValue(
            value: _pressedValue == null ? 0.0 : 1.0,
            spring: SpringCurve.fastSpatial,
            builder: (context, press, _) {
              final count = _entries.length;
              if (count == 0) {
                return const SizedBox(height: _SegmentState.height);
              }
              final presences = <double>[
                for (final entry in _entries)
                  entry.presence.value.clamp(0.0, 1.3),
              ];
              final gaps = <double>[
                for (var i = 0; i < count; i++)
                  i == 0
                      ? 0.0
                      : 2.0 * math.min(presences[i - 1], presences[i]).clamp(0.0, 1.0),
              ];
              var totalGap = 0.0;
              for (final gap in gaps) {
                totalGap += gap;
              }
              final availableWidth = math.max(
                0.0,
                constraints.maxWidth - totalGap,
              );
              final weights = <double>[];
              var totalWeight = 0.0;
              for (var i = 0; i < count; i++) {
                final entry = _entries[i];
                final double pressWeight;
                if (entry.exiting ||
                    _lastPressedValue == null ||
                    activeCount <= 1) {
                  pressWeight = 1.0;
                } else if (entry.value == _lastPressedValue) {
                  pressWeight = 1.0 + _pressGrowth * (activeCount - 1) * press;
                } else {
                  pressWeight = 1.0 - _pressGrowth * press;
                }
                final w = math.max(0.0, presences[i] * pressWeight);
                weights.add(w);
                totalWeight += w;
              }

              final widths = <double>[
                for (final w in weights)
                  totalWeight > 0 ? availableWidth * (w / totalWeight) : 0.0,
              ];
              var expandIndex = count - 1;
              for (var i = count - 1; i >= 0; i--) {
                if (!_entries[i].exiting && widths[i] > 0) {
                  expandIndex = i;
                  break;
                }
              }

              return SizedBox(
                height: _SegmentState.height,
                child: Row(
                  children: <Widget>[
                    for (var i = 0; i < count; i++) ...<Widget>[
                      if (gaps[i] > 0) SizedBox(width: gaps[i]),
                      if (i == expandIndex && !_entries[i].exiting)
                        Expanded(
                          child: _buildSegmentCell(
                            _entries[i],
                            _positionFor(i, count),
                            availableWidth,
                            activeCount,
                            expand: true,
                            targetWidth: widths[i],
                          ),
                        )
                      else
                        SizedBox(
                          width: widths[i],
                          child: _buildSegmentCell(
                            _entries[i],
                            _positionFor(i, count),
                            availableWidth,
                            activeCount,
                            expand: false,
                            targetWidth: widths[i],
                          ),
                        ),
                    ],
                  ],
                ),
              );
            },
          ),
        );
      },
    );
  }

  Widget _buildSegmentCell(
    _SegmentEntry<T> entry,
    _SegmentPosition position,
    double availableWidth,
    int activeCount, {
    required bool expand,
    required double targetWidth,
  }) {
    final segment = _segment(entry, position);
    final animatingPresence =
        entry.exiting ||
        entry.controller.isAnimating ||
        entry.presence.value < 0.999;
    if (!animatingPresence) {
      return segment;
    }
    final naturalDenominator = math.max(
      1,
      activeCount + (entry.exiting ? 1 : 0),
    );
    final naturalWidth = math.max(
      widget.minSegmentWidth,
      availableWidth / naturalDenominator,
    );
    return ClipRect(
      child: Opacity(
        opacity: entry.opacity.value.clamp(0.0, 1.0),
        child: OverflowBox(
          alignment: Alignment.center,
          minWidth: naturalWidth,
          maxWidth: naturalWidth,
          minHeight: _SegmentState.height,
          maxHeight: _SegmentState.height,
          child: IgnorePointer(ignoring: entry.exiting, child: segment),
        ),
      ),
    );
  }
}

enum _SegmentPosition { first, middle, last, alone }

class _Segment extends StatefulWidget {
  const _Segment({
    super.key,
    required this.label,
    required this.icon,
    required this.selected,
    required this.position,
    required this.pressed,
    required this.onPressed,
    required this.onPressedChanged,
  });

  final String label;
  final IconData? icon;
  final bool selected;
  final _SegmentPosition position;
  final bool pressed;
  final VoidCallback? onPressed;
  final ValueChanged<bool>? onPressedChanged;

  @override
  State<_Segment> createState() => _SegmentState();
}

class _SegmentState extends State<_Segment> {
  static const double height = 48;
  static const double _full = height / 2;

  /// Inner corner radius: small at rest, smaller while pressed, a full pill
  /// once selected.
  double get _innerTarget {
    if (widget.selected) {
      return _full;
    }
    return widget.pressed ? 4 : 8;
  }

  BorderRadius _radius(double inner) {
    const full = Radius.circular(_full);
    final corner = Radius.circular(inner.clamp(0.0, _full));
    return switch (widget.position) {
      _SegmentPosition.first => BorderRadius.horizontal(
        left: full,
        right: corner,
      ),
      _SegmentPosition.last => BorderRadius.horizontal(
        left: corner,
        right: full,
      ),
      _SegmentPosition.middle => BorderRadius.all(corner),
      _SegmentPosition.alone => BorderRadius.all(
        Radius.circular(widget.pressed && !widget.selected ? 14 : _full),
      ),
    };
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = widget.onPressed != null;
    final selected = widget.selected;
    var background = selected ? scheme.primary : scheme.surfaceContainerHighest;
    var foreground = selected ? scheme.onPrimary : scheme.onSurfaceVariant;
    if (!enabled) {
      background = selected
          ? scheme.onSurface.withAlpha(31)
          : scheme.onSurface.withAlpha(15);
      foreground = scheme.onSurface.withAlpha(97);
    }
    return Semantics(
      button: true,
      selected: selected,
      enabled: enabled,
      inMutuallyExclusiveGroup: true,
      label: widget.label,
      excludeSemantics: true,
      child: SpringValue(
        value: _innerTarget,
        spring: SpringCurve.fastSpatial,
        builder: (context, inner, child) => TweenAnimationBuilder<Color?>(
          tween: ColorTween(end: background),
          duration: springDuration(context, SpringCurve.defaultEffects),
          curve: SpringCurve.defaultEffects,
          builder: (context, color, child) => Material(
            color: color,
            animationDuration: Duration.zero,
            shape: RoundedRectangleBorder(borderRadius: _radius(inner)),
            clipBehavior: Clip.antiAlias,
            child: child,
          ),
          child: child,
        ),
        child: InkWell(
          onTap: widget.onPressed,
          onHighlightChanged: widget.onPressedChanged,
          child: SizedBox(
            height: height,
            child: LayoutBuilder(
              builder: (context, constraints) {
                final Widget leadingIcon;
                if (selected && constraints.maxWidth >= 112) {
                  leadingIcon = Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: Icon(
                      Icons.check_rounded,
                      size: 18,
                      color: foreground,
                    ),
                  );
                } else if (widget.icon != null && constraints.maxWidth >= 96) {
                  leadingIcon = Padding(
                    padding: const EdgeInsets.only(right: 6),
                    child: Icon(
                      widget.icon,
                      size: 18,
                      color: foreground,
                    ),
                  );
                } else {
                  leadingIcon = const SizedBox.shrink();
                }
                return Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 10),
                  child: Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: <Widget>[
                      AnimatedSize(
                        duration: springDuration(
                          context,
                          SpringCurve.fastSpatial,
                        ),
                        curve: SpringCurve.fastSpatial,
                        child: leadingIcon,
                      ),
                      Flexible(
                        child: AnimatedDefaultTextStyle(
                          duration: springDuration(
                            context,
                            SpringCurve.defaultEffects,
                          ),
                          curve: SpringCurve.defaultEffects,
                          style:
                              (theme.textTheme.labelLarge ?? const TextStyle())
                                  .copyWith(
                                    color: foreground,
                                    fontWeight: selected
                                        ? FontWeight.w700
                                        : FontWeight.w500,
                                  ),
                          child: Text(
                            widget.label,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                          ),
                        ),
                      ),
                    ],
                  ),
                );
              },
            ),
          ),
        ),
      ),
    );
  }
}

/// Large selectable option with an icon whose shape morphs when selected.
class ChoiceCard extends StatelessWidget {
  const ChoiceCard({
    super.key,
    required this.title,
    required this.description,
    required this.icon,
    required this.selected,
    required this.onSelected,
    this.selectedShape,
    this.highlightPulse = 0,
    this.highlightDelay = Duration.zero,
  });

  final String title;
  final String description;
  final IconData icon;
  final bool selected;
  final VoidCallback? onSelected;
  final RoundedPolygon? selectedShape;
  final int highlightPulse;
  final Duration highlightDelay;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = onSelected != null;
    final background = selected
        ? scheme.primaryContainer
        : groupItemColor(scheme);
    final foreground = selected ? scheme.onPrimaryContainer : scheme.onSurface;
    return Semantics(
      inMutuallyExclusiveGroup: true,
      checked: selected,
      enabled: enabled,
      // Corners on a spatial spring (slight overshoot), fill on an effects
      // spring, as in Expressive selection.
      child: SpringValue(
        value: selected ? 28 : 18,
        builder: (context, radius, child) => TweenAnimationBuilder<Color?>(
          tween: ColorTween(end: background),
          duration: springDuration(context, SpringCurve.defaultEffects),
          curve: SpringCurve.defaultEffects,
          builder: (context, color, child) => Material(
            color: color,
            animationDuration: Duration.zero,
            shape: RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(math.max(0, radius)),
            ),
            clipBehavior: Clip.antiAlias,
            child: child,
          ),
          child: child,
        ),
        child: InkWell(
          onTap: enabled && !selected
              ? () {
                  HapticFeedback.selectionClick();
                  onSelected!();
                }
              : null,
                  child: HighlightPulse(
                    pulse: highlightPulse,
                    delay: highlightDelay,
                    color: scheme.primary,
                    child: Opacity(
                      opacity: enabled ? 1 : 0.5,
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Row(
                          children: <Widget>[
                            SpringBounce(
                              trigger: (selected, highlightPulse),
                              child: ShapeIcon(
                                icon: icon,
                                size: 48,
                                shape: selected
                                    ? (selectedShape ??
                                          MaterialShapes.cookie9Sided)
                                    : MaterialShapes.circle,
                                background: selected
                                    ? scheme.primary
                                    : scheme.surfaceContainerHighest,
                                foreground: selected
                                    ? scheme.onPrimary
                                    : scheme.onSurfaceVariant,
                              ),
                            ),
                            const SizedBox(width: 16),
                            Expanded(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: <Widget>[
                                  Text(
                                    title,
                                    style: theme.textTheme.titleMedium
                                        ?.copyWith(color: foreground),
                                  ),
                                  const SizedBox(height: 2),
                                  Text(
                                    description,
                                    style: theme.textTheme.bodyMedium?.copyWith(
                                      color: selected
                                          ? scheme.onPrimaryContainer.withAlpha(
                                              204,
                                            )
                                          : scheme.onSurfaceVariant,
                                    ),
                                  ),
                                ],
                              ),
                            ),
                            const SizedBox(width: 8),
                            FadeScaleSwitch(
                              child: Icon(
                                selected
                                    ? Icons.check_circle_rounded
                                    : Icons.radio_button_unchecked_rounded,
                                key: ValueKey<bool>(selected),
                                color: selected
                                    ? scheme.primary
                                    : scheme.outline,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
            );
  }
}

enum NoteTone { info, warning, error, success }

/// Tonal callout for hints and problems.
class NoteCard extends StatelessWidget {
  const NoteCard({
    super.key,
    required this.text,
    this.icon,
    this.tone = NoteTone.info,
    this.action,
    this.animateText = false,
  });

  final String text;
  final IconData? icon;
  final NoteTone tone;
  final Widget? action;
  final bool animateText;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final (background, foreground, defaultIcon) = switch (tone) {
      NoteTone.info => (
        scheme.secondaryContainer.withAlpha(150),
        scheme.onSecondaryContainer,
        Icons.info_outline_rounded,
      ),
      NoteTone.warning => (
        scheme.tertiaryContainer,
        scheme.onTertiaryContainer,
        Icons.warning_amber_rounded,
      ),
      NoteTone.error => (
        scheme.errorContainer,
        scheme.onErrorContainer,
        Icons.error_outline_rounded,
      ),
      NoteTone.success => (
        scheme.primaryContainer,
        scheme.onPrimaryContainer,
        Icons.check_circle_outline_rounded,
      ),
    };
    return Container(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 14),
      decoration: BoxDecoration(
        color: background,
        borderRadius: BorderRadius.circular(20),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Icon(icon ?? defaultIcon, size: 20, color: foreground),
              const SizedBox(width: 12),
              Expanded(
                child: animateText
                    ? FadeThroughSwap(
                        animateSize: true,
                        alignment: Alignment.topLeft,
                        enterOffset: const Offset(0, 6),
                        child: SizedBox(
                          key: ValueKey<String>(text),
                          width: double.infinity,
                          child: Text(
                            text,
                            style: theme.textTheme.bodyMedium?.copyWith(
                              color: foreground,
                            ),
                          ),
                        ),
                      )
                    : Text(
                        text,
                        style: theme.textTheme.bodyMedium?.copyWith(
                          color: foreground,
                        ),
                      ),
              ),
            ],
          ),
          if (action != null)
            Padding(
              padding: const EdgeInsets.only(left: 32, top: 8),
              child: action,
            ),
        ],
      ),
    );
  }
}

/// Integer field with decrease/increase buttons.
class NumberStepper extends StatelessWidget {
  const NumberStepper({
    super.key,
    required this.value,
    required this.onChanged,
    required this.decreaseTooltip,
    required this.increaseTooltip,
    this.min = 0,
    this.max = 9999,
    this.label,
    this.enabled = true,
  });

  final String value;
  final ValueChanged<String> onChanged;
  final String decreaseTooltip;
  final String increaseTooltip;
  final int min;
  final int max;
  final String? label;
  final bool enabled;

  void _step(int delta) {
    final current = int.tryParse(value.trim()) ?? min;
    final next = (current + delta).clamp(min, max);
    if (next != current) {
      HapticFeedback.selectionClick();
    }
    onChanged(next.toString());
  }

  @override
  Widget build(BuildContext context) {
    final current = int.tryParse(value.trim());
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        IconButton.filledTonal(
          tooltip: decreaseTooltip,
          onPressed: enabled && (current == null || current > min)
              ? () => _step(-1)
              : null,
          icon: const Icon(Icons.remove_rounded),
        ),
        const SizedBox(width: 6),
        SizedBox(
          width: 72,
          child: SettingTextField(
            label: label,
            value: value,
            enabled: enabled,
            textAlign: TextAlign.center,
            dense: true,
            keyboardType: TextInputType.number,
            inputFormatters: <TextInputFormatter>[
              FilteringTextInputFormatter.digitsOnly,
            ],
            onChanged: onChanged,
          ),
        ),
        const SizedBox(width: 6),
        IconButton.filledTonal(
          tooltip: increaseTooltip,
          onPressed: enabled && (current == null || current < max)
              ? () => _step(1)
              : null,
          icon: const Icon(Icons.add_rounded),
        ),
      ],
    );
  }
}

/// Material 3 Expressive loading indicator: a shape that morphs through the
/// standard sequence while rotating. Falls back to a still shape when the
/// platform asks to reduce motion.
class ExpressiveLoadingIndicator extends StatefulWidget {
  const ExpressiveLoadingIndicator({
    super.key,
    this.size = 48,
    this.color,
    this.contained = false,
    this.containerColor,
    this.semanticsLabel,
  });

  final double size;
  final Color? color;
  final bool contained;
  final Color? containerColor;
  final String? semanticsLabel;

  static final List<RoundedPolygon> sequence = <RoundedPolygon>[
    MaterialShapes.softBurst,
    MaterialShapes.cookie9Sided,
    MaterialShapes.pentagon,
    MaterialShapes.pill,
    MaterialShapes.sunny,
    MaterialShapes.cookie4Sided,
    MaterialShapes.oval,
  ];

  @override
  State<ExpressiveLoadingIndicator> createState() =>
      _ExpressiveLoadingIndicatorState();
}

class _ExpressiveLoadingIndicatorState extends State<ExpressiveLoadingIndicator>
    with SingleTickerProviderStateMixin {
  static const Duration _morph = Duration(milliseconds: 650);

  late final AnimationController _controller = AnimationController(
    vsync: this,
    duration: _morph * ExpressiveLoadingIndicator.sequence.length,
  );
  late final List<MaterialShapeBorder> _borders = <MaterialShapeBorder>[
    for (final shape in ExpressiveLoadingIndicator.sequence)
      MaterialShapeBorder(shape: shape),
  ];

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final reduce = MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    if (reduce) {
      _controller.stop();
    } else if (!_controller.isAnimating) {
      _controller.repeat();
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final color =
        widget.color ??
        (widget.contained ? scheme.onPrimaryContainer : scheme.primary);
    final indicator = AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        final count = _borders.length;
        final position = _controller.value * count;
        final index = position.floor() % count;
        final raw = position - index;
        final local = Curves.easeInOutCubic.transform(raw);
        // Rotation settles each quarter turn with a spatial spring overshoot;
        // the morph itself stays within its endpoints.
        final turn = SpringCurve.fastSpatial.transform(raw);
        final border = ShapeBorder.lerp(
          _borders[index],
          _borders[(index + 1) % count],
          local,
        )!;
        // A constant spin plus a quarter turn per morph, as in the spec.
        final angle =
            (_controller.value * 2 * math.pi) + (index + turn) * math.pi / 2;
        return Transform.rotate(
          angle: angle,
          child: DecoratedBox(
            decoration: ShapeDecoration(shape: border, color: color),
          ),
        );
      },
    );
    final inner = widget.contained ? widget.size * 0.62 : widget.size;
    return Semantics(
      label: widget.semanticsLabel,
      child: SizedBox.square(
        dimension: widget.size,
        child: widget.contained
            ? DecoratedBox(
                decoration: ShapeDecoration(
                  shape: const CircleBorder(),
                  color: widget.containerColor ?? scheme.primaryContainer,
                ),
                child: Center(
                  child: SizedBox.square(dimension: inner, child: indicator),
                ),
              )
            : indicator,
      ),
    );
  }
}

/// Material 3 Expressive split button menu entry.
class ExpressiveSplitMenuItem {
  const ExpressiveSplitMenuItem({
    required this.label,
    required this.onSelected,
    this.icon,
    this.destructive = false,
  });

  final String label;
  final VoidCallback onSelected;
  final IconData? icon;
  final bool destructive;
}

/// Material 3 Expressive split button: primary capsule + 2dp gap + morphing
/// trailing dropdown trigger with rotating chevron.
class ExpressiveSplitButton extends StatefulWidget {
  const ExpressiveSplitButton({
    super.key,
    required this.label,
    required this.onPressed,
    required this.items,
    this.icon,
    this.tonal = false,
    this.height = 48,
  });

  final String label;
  final Widget? icon;
  final VoidCallback? onPressed;
  final List<ExpressiveSplitMenuItem> items;
  final bool tonal;
  final double height;

  @override
  State<ExpressiveSplitButton> createState() => _ExpressiveSplitButtonState();
}

class _ExpressiveSplitButtonState extends State<ExpressiveSplitButton> {
  final MenuController _menuController = MenuController();
  bool _leadingPressed = false;
  bool _trailingPressed = false;
  bool _menuOpen = false;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final enabled = widget.onPressed != null;
    final reduced = reduceMotion(context);
    final height = widget.height;
    final fullRadius = height / 2;

    final background = !enabled
        ? scheme.onSurface.withAlpha(31)
        : widget.tonal
        ? scheme.secondaryContainer
        : scheme.primary;
    final foreground = !enabled
        ? scheme.onSurface.withAlpha(97)
        : widget.tonal
        ? scheme.onSecondaryContainer
        : scheme.onPrimary;

    final leadingOuter = _leadingPressed ? 12.0 : fullRadius;
    final leadingInner = _leadingPressed ? 4.0 : 6.0;
    final trailingInner = _menuOpen
        ? fullRadius
        : (_trailingPressed ? 4.0 : 6.0);
    final trailingOuter = _menuOpen
        ? fullRadius
        : (_trailingPressed ? 12.0 : fullRadius);

    final leadingButton = Semantics(
      button: true,
      enabled: enabled,
      label: widget.label,
      excludeSemantics: true,
      child: SpringValue(
        value: _leadingPressed && !reduced ? 0.97 : 1.0,
        spring: SpringCurve.fastSpatial,
        builder: (context, squish, child) =>
            Transform.scale(scale: squish, child: child),
        child: SpringValue(
          value: leadingOuter,
          spring: SpringCurve.fastSpatial,
          builder: (context, outer, child) => SpringValue(
            value: leadingInner,
            spring: SpringCurve.fastSpatial,
            builder: (context, inner, child) => Material(
              color: background,
              animationDuration: Duration.zero,
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadiusDirectional.horizontal(
                  start: Radius.circular(outer.clamp(0.0, fullRadius)),
                  end: Radius.circular(inner.clamp(0.0, fullRadius)),
                ),
              ),
              clipBehavior: Clip.antiAlias,
              child: child,
            ),
            child: child,
          ),
          child: InkWell(
            onTap: enabled
                ? () {
                    HapticFeedback.mediumImpact();
                    widget.onPressed!();
                  }
                : null,
            onHighlightChanged: enabled
                ? (value) => setState(() => _leadingPressed = value)
                : null,
            child: SizedBox(
              height: height,
              child: Padding(
                padding: EdgeInsetsDirectional.fromSTEB(
                  widget.icon != null ? 18 : 22,
                  0,
                  18,
                  0,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    if (widget.icon != null) ...<Widget>[
                      IconTheme.merge(
                        data: IconThemeData(color: foreground, size: 20),
                        child: widget.icon!,
                      ),
                      const SizedBox(width: 8),
                    ],
                    Text(
                      widget.label,
                      maxLines: 1,
                      softWrap: false,
                      style: theme.textTheme.labelLarge?.copyWith(
                        color: foreground,
                        fontWeight: FontWeight.w600,
                        fontSize: 15,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );

    final menuEnabled = enabled && widget.items.isNotEmpty;
    final trailingTrigger = MenuAnchor(
      controller: _menuController,
      onOpen: () => setState(() => _menuOpen = true),
      onClose: () => setState(() => _menuOpen = false),
      menuChildren: <Widget>[
        for (final item in widget.items)
          MenuItemButton(
            leadingIcon: item.icon == null
                ? null
                : Icon(
                    item.icon,
                    color: item.destructive
                        ? scheme.error
                        : scheme.onSurfaceVariant,
                  ),
            onPressed: () {
              HapticFeedback.selectionClick();
              item.onSelected();
            },
            child: Text(
              item.label,
              style: item.destructive
                  ? theme.textTheme.bodyLarge?.copyWith(color: scheme.error)
                  : null,
            ),
          ),
      ],
      builder: (context, controller, child) => Semantics(
        button: true,
        enabled: menuEnabled,
        label: MaterialLocalizations.of(context).showMenuTooltip,
        excludeSemantics: true,
        child: SpringValue(
          value: trailingInner,
          spring: SpringCurve.fastSpatial,
          builder: (context, inner, child) => SpringValue(
            value: trailingOuter,
            spring: SpringCurve.fastSpatial,
            builder: (context, outer, child) => Material(
              color: background,
              animationDuration: Duration.zero,
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadiusDirectional.horizontal(
                  start: Radius.circular(inner.clamp(0.0, fullRadius)),
                  end: Radius.circular(outer.clamp(0.0, fullRadius)),
                ),
              ),
              clipBehavior: Clip.antiAlias,
              child: child,
            ),
            child: child,
          ),
          child: InkWell(
            onTap: menuEnabled
                ? () {
                    HapticFeedback.selectionClick();
                    if (controller.isOpen) {
                      controller.close();
                    } else {
                      controller.open();
                    }
                  }
                : null,
            onHighlightChanged: menuEnabled
                ? (value) => setState(() => _trailingPressed = value)
                : null,
            child: SizedBox(
              width: 44,
              height: height,
              child: Center(
                child: SpringValue(
                  value: _menuOpen ? 0.5 : 0.0,
                  spring: SpringCurve.fastSpatial,
                  builder: (context, turns, icon) => Transform.rotate(
                    angle: turns * 2 * math.pi,
                    child: icon,
                  ),
                  child: Icon(
                    Icons.keyboard_arrow_down_rounded,
                    size: 22,
                    color: foreground,
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        leadingButton,
        const SizedBox(width: 2),
        trailingTrigger,
      ],
    );
  }
}

/// Small labeled statistic used on the task page.
class StatBlock extends StatelessWidget {
  const StatBlock({
    super.key,
    required this.icon,
    required this.label,
    required this.value,
    this.highlight = false,
  });

  final IconData icon;
  final String label;
  final String value;
  final bool highlight;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final tint = highlight ? scheme.onTertiary : scheme.onSurfaceVariant;
    return Semantics(
      label: '$label $value',
      excludeSemantics: true,
      child: AnimatedContainer(
        duration: springDuration(context, SpringCurve.defaultEffects),
        curve: SpringCurve.defaultEffects,
        padding: const EdgeInsets.fromLTRB(16, 12, 16, 14),
        decoration: BoxDecoration(
          color: highlight
              ? scheme.tertiary
              : scheme.surfaceContainerLowest.withAlpha(150),
          borderRadius: BorderRadius.circular(20),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Row(
              children: <Widget>[
                Icon(icon, size: 16, color: tint),
                const SizedBox(width: 6),
                Flexible(
                  child: Text(
                    label,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: theme.textTheme.labelMedium?.copyWith(color: tint),
                  ),
                ),
              ],
            ),
            const SizedBox(height: 4),
            Text(
              value,
              maxLines: 1,
              style: theme.textTheme.headlineSmall?.copyWith(
                fontWeight: FontWeight.w800,
                letterSpacing: -0.4,
                fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
                color: highlight ? scheme.onTertiary : scheme.onSurface,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Content column used by every page: width-limited, centered, and entering
/// with the Material 3 Expressive staggered cascade.
class PageColumn extends StatelessWidget {
  const PageColumn({super.key, required this.children, this.maxWidth = 760});

  final List<Widget> children;
  final double maxWidth;

  @override
  Widget build(BuildContext context) {
    return Center(
      child: ConstrainedBox(
        constraints: BoxConstraints(maxWidth: maxWidth),
        child: StaggeredEntrance(children: children),
      ),
    );
  }
}

/// Vertical gap between groups on a page.
const Widget groupGap = SizedBox(height: 24);
