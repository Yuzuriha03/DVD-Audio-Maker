import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

/// Text field that keeps a local controller so typing never loses the caret
/// when the parent rebuilds, while still accepting external profile loads.
class SettingTextField extends StatefulWidget {
  const SettingTextField({
    super.key,
    required this.value,
    required this.onChanged,
    this.label,
    this.hint,
    this.helper,
    this.keyboardType,
    this.inputFormatters,
    this.suffixIcon,
    this.prefixIcon,
    this.enabled = true,
    this.readOnly = false,
    this.onTap,
    this.textAlign = TextAlign.start,
    this.dense = false,
    this.textInputAction,
    this.borderRadius,
    this.fillColor,
  });

  final String? label;
  final String value;
  final ValueChanged<String> onChanged;
  final String? hint;
  final String? helper;
  final TextInputType? keyboardType;
  final List<TextInputFormatter>? inputFormatters;
  final Widget? suffixIcon;
  final Widget? prefixIcon;
  final bool enabled;
  final bool readOnly;
  final VoidCallback? onTap;
  final TextAlign textAlign;
  final bool dense;
  final TextInputAction? textInputAction;
  final BorderRadius? borderRadius;
  final Color? fillColor;

  @override
  State<SettingTextField> createState() => _SettingTextFieldState();
}

class _SettingTextFieldState extends State<SettingTextField> {
  late final TextEditingController _controller = TextEditingController(
    text: widget.value,
  );

  @override
  void didUpdateWidget(covariant SettingTextField oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.value != oldWidget.value && widget.value != _controller.text) {
      _controller.value = TextEditingValue(
        text: widget.value,
        selection: TextSelection.collapsed(offset: widget.value.length),
      );
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final radius = widget.borderRadius;
    final unfocusedBorder = radius == null
        ? null
        : OutlineInputBorder(
            borderRadius: radius,
            borderSide: BorderSide.none,
          );
    final focusedBorder = radius == null
        ? null
        : OutlineInputBorder(
            borderRadius: radius,
            borderSide: BorderSide(
              color: Theme.of(context).colorScheme.primary,
              width: 2,
            ),
          );
    final field = TextField(
      controller: _controller,
      enabled: widget.enabled,
      readOnly: widget.readOnly,
      onTap: widget.onTap,
      showCursor: widget.readOnly ? false : null,
      enableInteractiveSelection: !widget.readOnly,
      keyboardType: widget.keyboardType,
      inputFormatters: widget.inputFormatters,
      onChanged: widget.onChanged,
      textAlign: widget.textAlign,
      textInputAction: widget.textInputAction ?? TextInputAction.done,
      onTapOutside: (_) => FocusManager.instance.primaryFocus?.unfocus(),
      decoration: InputDecoration(
        hintText: widget.hint,
        helperText: widget.helper,
        helperMaxLines: 3,
        suffixIcon: widget.suffixIcon,
        prefixIcon: widget.prefixIcon,
        isDense: widget.dense,
        fillColor: widget.fillColor,
        border: unfocusedBorder,
        enabledBorder: unfocusedBorder,
        disabledBorder: unfocusedBorder,
        focusedBorder: focusedBorder,
        contentPadding: widget.dense
            ? EdgeInsets.symmetric(
                horizontal: radius == null ? 8 : 16,
                vertical: 12,
              )
            : null,
      ),
    );
    final label = widget.label;
    if (label == null || label.isEmpty) {
      return field;
    }
    final theme = Theme.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Padding(
          padding: const EdgeInsetsDirectional.only(start: 4, bottom: 6),
          child: ExcludeSemantics(
            child: Text(
              label,
              style: theme.textTheme.labelMedium?.copyWith(
                color: widget.enabled
                    ? theme.colorScheme.onSurfaceVariant
                    : theme.colorScheme.onSurface.withAlpha(97),
              ),
            ),
          ),
        ),
        Semantics(label: label, child: field),
      ],
    );
  }
}

/// Shared text style for raw log output.
TextStyle logTextStyle(BuildContext context) {
  final theme = Theme.of(context);
  return theme.textTheme.bodySmall?.copyWith(
        fontFamily: 'monospace',
        height: 1.5,
        color: theme.colorScheme.onSurface,
      ) ??
      const TextStyle(fontFamily: 'monospace');
}
