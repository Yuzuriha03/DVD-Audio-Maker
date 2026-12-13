import 'package:flutter/scheduler.dart';
import 'package:material_ui/material_ui.dart';

import '../../theme/app_theme.dart';
import 'motion.dart';

/// Scales a standard button's Material, ink and label together. Both layer
/// builders in ButtonStyle sit inside the button's painted surface.
class SpringButton extends StatefulWidget {
  const SpringButton({super.key, required this.builder});

  /// Pass the supplied controller to the button's `statesController` so
  /// pointer, keyboard and cancelled gestures use the button's own state.
  final ButtonStyleButton Function(WidgetStatesController states) builder;

  @override
  State<SpringButton> createState() => _SpringButtonState();
}

class _SpringButtonState extends State<SpringButton> {
  late final _states = WidgetStatesController()..addListener(_syncPress);
  bool _pressed = false;

  void _syncPress() {
    final pressed = _states.value.contains(WidgetState.pressed);
    if (_pressed == pressed) return;
    // ButtonStyleButton can cancel a press while rebuilding a disabled child.
    if (SchedulerBinding.instance.schedulerPhase ==
        SchedulerPhase.persistentCallbacks) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) _syncPress();
      });
      return;
    }
    setState(() => _pressed = pressed);
  }

  @override
  void dispose() {
    _states.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final button = widget.builder(_states);
    assert(identical(button.statesController, _states));
    return SpringValue(
      value: _pressed && button.enabled && !reduceMotion(context) ? 0.96 : 1,
      spring: SpringCurve.fastSpatial,
      builder: (context, scale, child) =>
          Transform.scale(scale: scale, transformHitTests: false, child: child),
      child: button,
    );
  }
}
