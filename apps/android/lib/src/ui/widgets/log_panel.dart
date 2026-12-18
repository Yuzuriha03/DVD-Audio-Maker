import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../services/app_controller.dart';
import 'common.dart';
import 'expressive.dart';
import 'expressive_navigation.dart';
import 'motion.dart';
import 'spring_button.dart';

/// Rows grow only by appending. A snapshot holds its length so a fading
/// view keeps the same visible prefix while newer messages arrive.
class LogViewData {
  LogViewData(this.rows) : rowCount = rows.length;

  final List<String> rows;
  final int rowCount;

  bool get isEmpty => rowCount == 0;
  String get text => rows.take(rowCount).join('\n');
}

LogViewData resolveLogView(
  AppController controller, {
  required bool issuesOnly,
  required String query,
}) => LogViewData(
  controller.logRows(issuesOnly: issuesOnly, query: query.trim()),
);

/// Search field shared by the inline task log and its full-screen viewer.
class LogSearchField extends StatelessWidget {
  const LogSearchField({
    super.key,
    required this.query,
    required this.placeholder,
    required this.clearLabel,
    required this.onChanged,
    this.fieldKey,
    this.elevatedOnCanvas = false,
  });

  final String query;
  final String placeholder;
  final String clearLabel;
  final ValueChanged<String> onChanged;
  final Key? fieldKey;
  final bool elevatedOnCanvas;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Semantics(
      label: placeholder,
      child: SettingTextField(
        key: fieldKey,
        value: query,
        hint: placeholder,
        borderRadius: BorderRadius.circular(28),
        fillColor: elevatedOnCanvas ? groupItemColor(scheme) : null,
        prefixIcon: const Icon(Icons.search_rounded),
        suffixIcon: query.isEmpty
            ? null
            : SpringButton.icon(
                builder: (states) => IconButton(
                  statesController: states,
                  tooltip: clearLabel,
                  onPressed: () => onChanged(''),
                  icon: const Icon(Icons.close_rounded),
                ),
              ),
        dense: true,
        textInputAction: TextInputAction.search,
        onChanged: onChanged,
      ),
    );
  }
}

/// Scrollable monospace log that follows the newest line unless the reader
/// has scrolled up.
class LogPanel extends StatelessWidget {
  const LogPanel({
    super.key,
    required this.view,
    required this.emptyLabel,
    this.issuesOnly = false,
    this.maxHeight = 320,
    this.expand = false,
    this.contentPadding = const EdgeInsets.all(14),
  });

  final LogViewData view;
  final String emptyLabel;
  final bool issuesOnly;
  final double maxHeight;

  /// Fills the available height instead of [maxHeight] (full-screen viewer).
  final bool expand;
  final EdgeInsetsGeometry contentPadding;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final empty = view.isEmpty;
    final bounds = expand
        ? const BoxConstraints()
        : BoxConstraints(maxHeight: maxHeight, minHeight: 120);
    final panelColor = expand
        ? groupItemColor(scheme)
        : (scheme.brightness == Brightness.dark
              ? scheme.surfaceContainerLowest.withAlpha(150)
              : scheme.surfaceContainer);
    return Container(
      width: double.infinity,
      constraints: bounds,
      decoration: BoxDecoration(
        color: panelColor,
        borderRadius: BorderRadius.circular(expand ? 28 : 20),
      ),
      clipBehavior: Clip.antiAlias,
      child: FadeThroughSwap(
        animateSize: !expand,
        alignment: Alignment.topCenter,
        child: ConstrainedBox(
          // Keep a bounded viewport on the outgoing layer. Only filter and
          // empty-state changes swap views; appends update the current list.
          key: ValueKey((empty, !empty && issuesOnly)),
          constraints: bounds,
          child: empty
              ? Center(
                  heightFactor: expand ? null : 1,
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
                          emptyLabel,
                          textAlign: TextAlign.center,
                          style: theme.textTheme.bodyMedium?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ],
                    ),
                  ),
                )
              : _LogLines(
                  view: view,
                  expand: expand,
                  contentPadding: contentPadding,
                ),
        ),
      ),
    );
  }
}

/// Virtualized list over a stable controller-owned row list and snapshot
/// length. Appends keep the same list identity; resets replace it.
class _LogLines extends StatefulWidget {
  const _LogLines({
    required this.view,
    required this.expand,
    required this.contentPadding,
  });

  final LogViewData view;
  final bool expand;
  final EdgeInsetsGeometry contentPadding;

  @override
  State<_LogLines> createState() => _LogLinesState();
}

class _LogLinesState extends State<_LogLines> {
  final _scroll = ScrollController(keepScrollOffset: false);
  bool _followTail = true;

  @override
  void initState() {
    super.initState();
    // Remember the reader's position before wrapping or appending changes
    // the estimated height of the virtual list.
    _scroll.addListener(() {
      _followTail = _scroll.position.extentAfter <= 120;
    });
  }

  bool _onMetricsChanged(ScrollMetricsNotification notification) {
    if (notification.depth != 0 || !_scroll.hasClients) return false;
    final position = _scroll.position;
    if (position.extentAfter == 0) {
      _followTail = true;
    } else if (_followTail && !position.isScrollingNotifier.value) {
      position.jumpTo(position.maxScrollExtent);
    }
    return false;
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final style = logTextStyle(context);
    final rows = widget.view.rows;
    return Scrollbar(
      controller: _scroll,
      child: SelectionArea(
        child: NotificationListener<ScrollMetricsNotification>(
          onNotification: _onMetricsChanged,
          child: ListView.builder(
            controller: _scroll,
            shrinkWrap: !widget.expand && widget.view.rowCount <= 16,
            padding: widget.contentPadding,
            itemCount: widget.view.rowCount,
            itemBuilder: (context, index) => Text(rows[index], style: style),
          ),
        ),
      ),
    );
  }
}

/// Full-screen, live-updating view of the task log with a floating MD3E toolbar.
class LogViewerPage extends StatefulWidget {
  const LogViewerPage({
    super.key,
    required this.controller,
    this.issuesOnly = false,
    this.query = '',
    this.onIssuesOnlyChanged,
    this.onQueryChanged,
  });

  final AppController controller;
  final bool issuesOnly;
  final String query;
  final ValueChanged<bool>? onIssuesOnlyChanged;
  final ValueChanged<String>? onQueryChanged;

  @override
  State<LogViewerPage> createState() => _LogViewerPageState();
}

class _LogViewerPageState extends State<LogViewerPage> {
  late bool _issuesOnly = widget.issuesOnly;
  late String _query = widget.query;

  @override
  void didUpdateWidget(covariant LogViewerPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.issuesOnly != oldWidget.issuesOnly &&
        widget.issuesOnly != _issuesOnly) {
      _issuesOnly = widget.issuesOnly;
    }
    if (widget.query != oldWidget.query && widget.query != _query) {
      _query = widget.query;
    }
  }

  void _setQuery(String value) {
    if (_query == value) return;
    setState(() => _query = value);
    widget.onQueryChanged?.call(value);
  }

  void _showSnackBar(BuildContext context, String message) {
    final bottomInset = MediaQuery.paddingOf(context).bottom;
    final messenger = ScaffoldMessenger.of(context);
    messenger.hideCurrentSnackBar();
    messenger.showSnackBar(
      SnackBar(
        behavior: SnackBarBehavior.floating,
        margin: EdgeInsets.fromLTRB(16, 0, 16, 84 + bottomInset),
        content: Text(message),
      ),
    );
  }

  Widget _toolbar(BuildContext context, LogViewData view) {
    final controller = widget.controller;
    final strings = controller.strings;
    return ExpressiveFloatingToolbar(
      actions: <ExpressiveToolbarAction>[
        ExpressiveToolbarAction(
          icon: Icons.filter_list_rounded,
          selectedIcon: Icons.check_rounded,
          label: strings.onlyIssues,
          selected: _issuesOnly,
          showLabel: true,
          onPressed: () {
            final next = !_issuesOnly;
            setState(() => _issuesOnly = next);
            widget.onIssuesOnlyChanged?.call(next);
          },
        ),
        ExpressiveToolbarAction(
          icon: Icons.copy_rounded,
          label: strings.copyLog,
          onPressed: view.isEmpty
              ? null
              : () async {
                  await Clipboard.setData(ClipboardData(text: view.text));
                  if (context.mounted) {
                    _showSnackBar(context, strings.logCopied);
                  }
                },
        ),
        ExpressiveToolbarAction(
          icon: Icons.download_rounded,
          label: strings.exportLog,
          onPressed: !controller.hasLog
              ? null
              : () async {
                  try {
                    final saved = await controller.exportLog();
                    if (context.mounted && saved) {
                      _showSnackBar(context, strings.logExported);
                    }
                  } catch (_) {
                    if (context.mounted) {
                      _showSnackBar(context, strings.logExportFailed);
                    }
                  }
                },
        ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final controller = widget.controller;
    final bottomInset = MediaQuery.paddingOf(context).bottom;
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        final strings = controller.strings;
        final scheme = Theme.of(context).colorScheme;
        final view = resolveLogView(
          controller,
          issuesOnly: _issuesOnly,
          query: _query,
        );
        final emptyLabel = _query.trim().isNotEmpty
            ? strings.logEmptySearch
            : _issuesOnly
            ? strings.logEmptyIssues
            : strings.logEmpty;
        return Scaffold(
          backgroundColor: scheme.surfaceContainer,
          appBar: AppBar(
            backgroundColor: scheme.surfaceContainer,
            title: Text(strings.sectionLog),
          ),
          body: SafeArea(
            top: false,
            bottom: false,
            child: Column(
              children: <Widget>[
                Padding(
                  padding: const EdgeInsets.fromLTRB(12, 6, 12, 8),
                  child: LogSearchField(
                    fieldKey: const ValueKey<String>('fullscreen-log-search'),
                    query: _query,
                    placeholder: strings.logSearchPlaceholder,
                    clearLabel: strings.clearSearch,
                    elevatedOnCanvas: true,
                    onChanged: _setQuery,
                  ),
                ),
                Expanded(
                  child: Padding(
                    padding: const EdgeInsets.fromLTRB(12, 0, 12, 12),
                    child: SizedBox.expand(
                      child: Stack(
                        alignment: Alignment.bottomCenter,
                        children: <Widget>[
                          Positioned.fill(
                            child: LogPanel(
                              view: view,
                              emptyLabel: emptyLabel,
                              issuesOnly: _issuesOnly,
                              expand: true,
                              contentPadding: EdgeInsets.fromLTRB(
                                14,
                                14,
                                14,
                                96 + bottomInset,
                              ),
                            ),
                          ),
                          StaggeredEntrance(
                            distance: 28,
                            layoutBuilder: (items) => items.single,
                            children: <Widget>[
                              SafeArea(
                                top: false,
                                child: Padding(
                                  padding: const EdgeInsets.only(bottom: 12),
                                  child: _toolbar(context, view),
                                ),
                              ),
                            ],
                          ),
                        ],
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}
