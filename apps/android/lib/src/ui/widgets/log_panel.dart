import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import 'common.dart';
import 'expressive_navigation.dart';

/// Scrollable monospace log that follows the newest line unless the reader
/// has scrolled up.
class LogPanel extends StatefulWidget {
  const LogPanel({
    super.key,
    required this.text,
    required this.emptyLabel,
    this.maxHeight = 320,
    this.expand = false,
    this.contentPadding = const EdgeInsets.all(14),
  });

  final String text;
  final String emptyLabel;
  final double maxHeight;

  /// Fills the available height instead of [maxHeight] (full-screen viewer).
  final bool expand;
  final EdgeInsetsGeometry contentPadding;

  @override
  State<LogPanel> createState() => _LogPanelState();
}

class _LogPanelState extends State<LogPanel> {
  final ScrollController _scroll = ScrollController();
  bool _followTail = true;
  late List<String> _lines = _splitLines(widget.text);

  static List<String> _splitLines(String raw) {
    final trimmed = raw.trim();
    return trimmed.isEmpty ? <String>[] : trimmed.split('\n');
  }

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_onScroll);
    if (widget.expand) {
      _jumpToEnd();
    }
  }

  void _onScroll() {
    if (!_scroll.hasClients) {
      return;
    }
    final position = _scroll.position;
    _followTail = position.maxScrollExtent - position.pixels <= 120;
  }

  void _jumpToEnd() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scroll.hasClients) {
        return;
      }
      _scroll.jumpTo(_scroll.position.maxScrollExtent);
    });
  }

  @override
  void didUpdateWidget(covariant LogPanel oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.text != oldWidget.text) {
      final previous = oldWidget.text;
      if (_lines.isNotEmpty &&
          widget.text.length > previous.length &&
          widget.text.startsWith('\n', previous.length) &&
          widget.text.startsWith(previous) &&
          previous.trimRight().length == previous.length) {
        final appended = widget.text.substring(previous.length + 1).trimRight();
        if (appended.isNotEmpty) {
          _lines.addAll(appended.split('\n'));
        }
      } else {
        _lines = _splitLines(widget.text);
      }
      if (_lines.isNotEmpty) {
        if (_scroll.hasClients) {
          final position = _scroll.position;
          _followTail = position.maxScrollExtent - position.pixels <= 120;
        }
        if (_followTail) {
          _jumpToEnd();
        }
      }
    }
  }

  @override
  void dispose() {
    _scroll.removeListener(_onScroll);
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final Widget body;
    if (_lines.isEmpty) {
      body = Center(
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Icon(
                Icons.notes_rounded,
                size: 32,
                color: scheme.onSurfaceVariant.withAlpha(150),
              ),
              const SizedBox(height: 8),
              Text(
                widget.emptyLabel,
                textAlign: TextAlign.center,
                style: theme.textTheme.bodyMedium?.copyWith(
                  color: scheme.onSurfaceVariant,
                ),
              ),
            ],
          ),
        ),
      );
    } else {
      final style = logTextStyle(context);
      body = Scrollbar(
        controller: _scroll,
        child: SelectionArea(
          child: ListView.builder(
            controller: _scroll,
            shrinkWrap: !widget.expand && _lines.length <= 16,
            padding: widget.contentPadding,
            itemCount: _lines.length,
            itemBuilder: (context, index) => Text(_lines[index], style: style),
          ),
        ),
      );
    }
    return Container(
      width: double.infinity,
      constraints: widget.expand
          ? null
          : BoxConstraints(maxHeight: widget.maxHeight, minHeight: 120),
      decoration: BoxDecoration(
        color: scheme.surfaceContainerHighest.withAlpha(140),
        borderRadius: BorderRadius.circular(18),
      ),
      clipBehavior: Clip.antiAlias,
      child: body,
    );
  }
}

/// Full-screen, live-updating view of the task log with a floating MD3E toolbar.
class LogViewerPage extends StatefulWidget {
  const LogViewerPage({
    super.key,
    required this.controller,
    this.issuesOnly = false,
  });

  final AppController controller;
  final bool issuesOnly;

  @override
  State<LogViewerPage> createState() => _LogViewerPageState();
}

class _LogViewerPageState extends State<LogViewerPage> {
  late bool _issuesOnly = widget.issuesOnly;

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final strings = controller.strings;
        final scheme = Theme.of(context).colorScheme;
        final text = _issuesOnly
            ? controller.problemLogText
            : controller.logText;
        return Scaffold(
          backgroundColor: scheme.surfaceContainer,
          appBar: AppBar(
            backgroundColor: scheme.surfaceContainer,
            title: Text(strings.sectionLog),
          ),
          body: SafeArea(
            top: false,
            bottom: false,
            child: Padding(
              padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
              child: SizedBox.expand(
                child: Stack(
                  alignment: Alignment.bottomCenter,
                  children: <Widget>[
                    Positioned.fill(
                      child: LogPanel(
                        text: text,
                        emptyLabel: strings.logEmpty,
                        expand: true,
                        contentPadding: const EdgeInsets.fromLTRB(
                          14,
                          14,
                          14,
                          96,
                        ),
                      ),
                    ),
                    SafeArea(
                      top: false,
                      child: Padding(
                        padding: const EdgeInsets.only(bottom: 12),
                        child: ExpressiveFloatingToolbar(
                          actions: <ExpressiveToolbarAction>[
                            ExpressiveToolbarAction(
                              icon: Icons.filter_list_rounded,
                              selectedIcon: Icons.filter_list_rounded,
                              label: strings.onlyIssues,
                              selected: _issuesOnly,
                              showLabel: true,
                              onPressed: () =>
                                  setState(() => _issuesOnly = !_issuesOnly),
                            ),
                            ExpressiveToolbarAction(
                              icon: Icons.copy_rounded,
                              label: strings.copyLog,
                              onPressed: text.isEmpty
                                  ? null
                                  : () async {
                                      await Clipboard.setData(
                                        ClipboardData(text: text),
                                      );
                                      if (context.mounted) {
                                        ScaffoldMessenger.of(
                                          context,
                                        ).showSnackBar(
                                          SnackBar(
                                            content: Text(strings.logCopied),
                                          ),
                                        );
                                      }
                                    },
                            ),
                            ExpressiveToolbarAction(
                              icon: Icons.download_rounded,
                              label: strings.exportLog,
                              onPressed: controller.logText.isEmpty
                                  ? null
                                  : () async {
                                      try {
                                        final saved = await controller
                                            .exportLog();
                                        if (context.mounted && saved) {
                                          ScaffoldMessenger.of(context)
                                              .showSnackBar(
                                                SnackBar(
                                                  content: Text(
                                                    strings.logExported,
                                                  ),
                                                ),
                                              );
                                        }
                                      } catch (_) {
                                        if (context.mounted) {
                                          ScaffoldMessenger.of(context)
                                              .showSnackBar(
                                                SnackBar(
                                                  content: Text(
                                                    strings.logExportFailed,
                                                  ),
                                                ),
                                              );
                                        }
                                      }
                                    },
                            ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }
}
