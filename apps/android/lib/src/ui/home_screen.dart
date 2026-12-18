import 'dart:async';

import 'package:flutter/rendering.dart' show OverflowBoxFit;
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../localization/app_strings.dart';
import '../services/app_controller.dart';
import '../services/update_service.dart';
import '../theme/app_theme.dart';
import 'author_credits_page.dart';
import 'sections/audio_section.dart';
import 'sections/basics_section.dart';
import 'sections/menu_section.dart';
import 'sections/task_section.dart';
import 'settings_page.dart';
import 'widgets/expressive.dart';
import 'widgets/expressive_navigation.dart';
import 'widgets/motion.dart';
import 'widgets/page_header.dart';
import 'widgets/spring_button.dart';

enum RecoveryChoice { continueBuild, restartBuild }

/// Root shell: adaptive navigation, the primary build action and the build
/// lifecycle dialogs.
///
/// * Compact width: floating navigation capsule and a floating extended FAB
///   (turning into a split Continue/Restart button when resumable progress
///   exists) that hides while scrolling down.
/// * Medium and expanded width: [ExpressiveNavigationRail] with the FAB at its top.
class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key, required this.controller, this.updateService});

  final AppController controller;
  final UpdateService? updateService;

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> {
  static const int _taskIndex = 3;

  int _index = 0;
  AudioFocusTarget? _audioFocusTarget;
  int _audioFocusToken = 0;
  bool _menuFocusActive = false;
  int _menuFocusToken = 0;
  bool _buildFlow = false;

  /// Only the unfinished-task check shows the loading shape on the button;
  /// dialogs that follow keep it disabled but still.
  bool _checkingUnfinished = false;
  bool _wasRunning = false;

  /// Phones: the floating build button hides while scrolling down so it
  /// never covers a control, and returns on scroll up or at either end.
  final _fabShown = ValueNotifier<bool>(true);

  /// Travel the page has to build up in a direction before the button
  /// reacts: leaving takes a real scroll, coming back needs less, so a shaky
  /// finger neither flickers the button nor keeps it away for long.
  static const double _fabHideTravel = 24;
  static const double _fabShowTravel = 8;
  double _fabDownTravel = 0;
  double _fabUpTravel = 0;

  // A page that is fading out can still send ballistic scroll notifications.
  // Each visit gets its own key, even for a quick A → B → A switch.
  GlobalKey _pageContentKey = GlobalKey();
  int _taskScrollEpoch = 0;
  TaskPhase _lastPhase = TaskPhase.idle;
  bool? _lastUseRail;

  AppController get _controller => widget.controller;

  @override
  void initState() {
    super.initState();
    _listenToController();
  }

  @override
  void didUpdateWidget(HomeScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.controller != _controller) {
      oldWidget.controller.removeListener(_onControllerChanged);
      _listenToController();
    }
  }

  void _listenToController() {
    _lastPhase = _controller.phase;
    _wasRunning = _controller.isRunning;
    if (_wasRunning) {
      _showRunningTask();
    }
    _controller.addListener(_onControllerChanged);
    unawaited(_controller.refreshUnfinishedProgress());
  }

  void _onControllerChanged() {
    final running = _controller.isRunning;
    // Progress ticks only affect the task section. The navigation badge,
    // locks and build button change at the start and end of the run.
    if (!running || !_wasRunning) {
      setState(() {
        _wasRunning = running;
        if (running) {
          _showRunningTask();
        }
      });
    }
    final phase = _controller.phase;
    if (phase != _lastPhase) {
      if (phase == TaskPhase.success) {
        HapticFeedback.heavyImpact();
      } else if (phase == TaskPhase.failure) {
        HapticFeedback.vibrate();
      }
      _lastPhase = phase;
    }
  }

  void _showRunningTask() {
    final content = _index == _taskIndex
        ? _pageContentKey.currentContext
        : null;
    if (content == null) {
      // Start a fresh visit without restoring an earlier task's offset.
      _taskScrollEpoch++;
      _changeTab(_taskIndex);
      return;
    }
    // Keep the mounted status hero so it can animate into the running state.
    _resetFab();
    final position = Scrollable.of(content).position;
    if (position.pixels == 0 && !position.isScrollingNotifier.value) {
      return;
    }
    final duration = springDuration(context, SpringCurve.defaultEffects);
    if (duration == Duration.zero || position.pixels == 0) {
      position.jumpTo(0);
    } else {
      unawaited(
        position.animateTo(
          0,
          duration: duration,
          curve: SpringCurve.defaultEffects,
        ),
      );
    }
  }

  @override
  void dispose() {
    _controller.removeListener(_onControllerChanged);
    _fabShown.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final strings = _controller.strings;
    return LayoutBuilder(
      builder: (context, constraints) {
        final useRail = constraints.maxWidth >= 600;
        if (_lastUseRail == true && !useRail && !_fabShown.value) {
          _fabDownTravel = 0;
          _fabUpTravel = 0;
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (mounted && _lastUseRail == false && !_fabShown.value) {
              _resetFab();
            }
          });
        }
        _lastUseRail = useRail;
        final scheme = Theme.of(context).colorScheme;
        final bottomInset = MediaQuery.paddingOf(context).bottom;
        // Reuse the controls and the editor while only their layout changes.
        // On a fold directly to a phone, slide the old rail off the leading
        // edge before it can squeeze the editor below a phone's width.
        late final rail = LimitedBox(
          maxWidth: (constraints.maxWidth - 320).clamp(0.0, double.infinity),
          child: OverflowBox(
            fit: OverflowBoxFit.deferToChild,
            maxWidth: double.infinity,
            alignment: AlignmentDirectional.centerEnd,
            child: _buildRail(
              strings,
              extended: constraints.maxWidth >= 1200,
              background: Colors.transparent,
              active: useRail,
            ),
          ),
        );
        late final bar = _buildBar(strings);
        late final fab = ValueListenableBuilder<bool>(
          valueListenable: _fabShown,
          builder: (context, shown, _) =>
              _buildFab(strings, shown: shown, active: !useRail),
        );
        return PopScope(
          canPop: !_controller.isRunning,
          onPopInvokedWithResult: (didPop, result) {
            if (!didPop) {
              _confirmExit();
            }
          },
          child: SpringValue(
            value: useRail ? 1 : 0,
            spring: SpringCurve.defaultEffects,
            child: _buildSection(),
            builder: (context, value, section) {
              final amount = value.clamp(0.0, 1.0);
              return Scaffold(
                backgroundColor: Color.lerp(
                  scheme.surfaceContainer,
                  scheme.surfaceContainerHigh,
                  amount,
                ),
                body: Row(
                  children: [
                    if (amount > 0)
                      _NavigationTransition(
                        axis: Axis.horizontal,
                        active: useRail,
                        amount: amount,
                        child: rail,
                      ),
                    Expanded(
                      child: _PageSurface(
                        amount: amount,
                        bottomInset: bottomInset,
                        child: _buildPage(
                          strings,
                          compact: !useRail,
                          background: scheme.surfaceContainer,
                          railAmount: amount,
                          section: section!,
                        ),
                      ),
                    ),
                  ],
                ),
                floatingActionButton: _NavigationTransition(
                  active: !useRail,
                  amount: 1 - amount,
                  child: amount == 1 ? const SizedBox.shrink() : fab,
                ),
                bottomNavigationBar: amount == 1
                    ? null
                    : _NavigationTransition(
                        axis: Axis.vertical,
                        active: !useRail,
                        amount: 1 - amount,
                        child: bar,
                      ),
              );
            },
          ),
        );
      },
    );
  }

  String _pageTitle(AppStrings strings) => switch (_index) {
    1 => strings.tabAudio,
    2 => strings.tabMenu,
    _taskIndex => strings.tabTask,
    _ => strings.tabSetup,
  };

  String _pageSubtitle(AppStrings strings) => switch (_index) {
    1 => strings.audioSubtitle,
    2 => strings.menuSubtitle,
    _taskIndex => strings.taskSubtitle,
    _ => strings.setupSubtitle,
  };

  Widget _buildPage(
    AppStrings strings, {
    required bool compact,
    required Color background,
    required double railAmount,
    required Widget section,
  }) {
    // Room below the content so the floating action button never covers the
    // last control on phones (Scaffold already reserves the navigation bar).
    final mediaPadding = MediaQuery.paddingOf(context);
    final basePadding = EdgeInsets.lerp(
      const EdgeInsets.fromLTRB(16, 4, 16, 112),
      const EdgeInsets.fromLTRB(24, 4, 24, 36),
      railAmount,
    )!;
    final padding =
        basePadding +
        EdgeInsets.only(left: mediaPadding.left, right: mediaPadding.right);
    final pageKey = _pageContentKey;
    final scroll = NotificationListener<ScrollNotification>(
      onNotification: (notification) {
        if (pageKey != _pageContentKey) {
          return false;
        }
        if (notification is ScrollEndNotification) {
          _revealFabAtEdges(notification);
          return PageHeader.snapScrollEnd(context, notification);
        }
        if (compact && notification is ScrollUpdateNotification) {
          return _trackFabVisibility(notification);
        }
        return false;
      },
      child: CustomScrollView(
        key: _index == _taskIndex
            ? PageStorageKey<String>('task-$_taskScrollEpoch')
            : PageStorageKey<int>(_index),
        slivers: <Widget>[
          PageHeader(
            background: background,
            title: _pageTitle(strings),
            subtitle: _pageSubtitle(strings),
            actions: <Widget>[
              SpringButton.icon(
                builder: (states) => IconButton.filledTonal(
                  statesController: states,
                  tooltip: strings.settings,
                  icon: const Icon(Icons.settings_outlined),
                  onPressed: _openSettings,
                ),
              ),
            ],
          ),
          SliverPadding(
            key: pageKey,
            padding: padding,
            sliver: SliverToBoxAdapter(child: section),
          ),
        ],
      ),
    );
    // Expressive tab change: the old page fades out on a fast effects spring
    // and the new page fades in with its groups cascading up on spatial
    // springs (see StaggeredEntrance in PageColumn).
    return FadeThroughSwitcher(
      child: KeyedSubtree(key: ValueKey<int>(_index), child: scroll),
    );
  }

  /// At the top or the bottom nothing can sit under the button (the page
  /// keeps bottom padding for it), so bring it back.
  void _revealFabAtEdges(ScrollEndNotification notification) {
    final metrics = notification.metrics;
    if (notification.depth != 0 ||
        metrics.axis != Axis.vertical ||
        _fabShown.value) {
      return;
    }
    final atEdge =
        metrics.pixels <= metrics.minScrollExtent + 1 ||
        metrics.pixels >= metrics.maxScrollExtent - 1;
    if (atEdge) {
      _resetFab();
    }
  }

  /// Hides the floating button while the page travels down and brings it back
  /// as soon as the page comes up again.
  ///
  /// Both directions need some travel before they act, so a nudge or a shaky
  /// finger does not flicker the button, and stretching past either end of the
  /// page reports movement without scrolling, so it is ignored.
  bool _trackFabVisibility(ScrollUpdateNotification notification) {
    final metrics = notification.metrics;
    if (notification.depth != 0 || metrics.axis != Axis.vertical) {
      return false;
    }
    // Positive deltas move the page down, negative ones bring it back up.
    final delta = notification.scrollDelta;
    if (delta == null || delta == 0) {
      return false;
    }
    // Nothing can slide under the button while the page does not scroll.
    if (metrics.maxScrollExtent - metrics.minScrollExtent <= 1) {
      _resetFab();
      return false;
    }
    if (delta > 0) {
      if (metrics.pixels >= metrics.maxScrollExtent - 0.5) {
        return false;
      }
      _fabUpTravel = 0;
      _fabDownTravel += delta;
      if (_fabShown.value && _fabDownTravel >= _fabHideTravel) {
        _fabDownTravel = 0;
        _fabShown.value = false;
      }
      return false;
    }
    if (metrics.pixels <= metrics.minScrollExtent + 0.5) {
      return false;
    }
    _fabDownTravel = 0;
    _fabUpTravel -= delta;
    if (!_fabShown.value && _fabUpTravel >= _fabShowTravel) {
      _resetFab();
    }
    return false;
  }

  void _resetFab() {
    _fabShown.value = true;
    _fabDownTravel = 0;
    _fabUpTravel = 0;
  }

  void _changeTab(int index) {
    _pageContentKey = GlobalKey();
    _index = index;
    _audioFocusTarget = null;
    _menuFocusActive = false;
    _resetFab();
  }

  void _selectTab(int index) {
    if (_controller.isRunning || index == _index) {
      return;
    }
    HapticFeedback.selectionClick();
    setState(() => _changeTab(index));
  }

  void _openAudioTarget(AudioFocusTarget target) {
    if (_controller.isRunning) {
      return;
    }
    setState(() {
      _changeTab(1);
      _audioFocusTarget = target;
      _audioFocusToken++;
    });
  }

  void _openMenuOption() {
    if (_controller.isRunning) {
      return;
    }
    setState(() {
      _changeTab(2);
      _menuFocusActive = true;
      _menuFocusToken++;
    });
  }

  Widget _buildSection() {
    if (_index == _taskIndex) {
      return AnimatedBuilder(
        animation: _controller,
        builder: (context, _) => TaskSection(
          controller: _controller,
          onResumeBuild: () => _runBuildFlow(forcedAction: 'build_continue'),
          onRestartBuild: () => _runBuildFlow(forcedAction: 'build_restart'),
        ),
      );
    }
    final running = _controller.isRunning;
    final section = switch (_index) {
      1 => AudioSection(
        controller: _controller,
        focusTarget: _audioFocusTarget,
        focusToken: _audioFocusTarget == null ? 0 : _audioFocusToken,
      ),
      2 => MenuSection(
        controller: _controller,
        focusMenuToken: _menuFocusActive ? _menuFocusToken : 0,
      ),
      _ => BasicsSection(
        controller: _controller,
        onOpenSettings: _openSettings,
        onOpenAudioTarget: _openAudioTarget,
        onOpenMenuTarget: _openMenuOption,
      ),
    };
    return IgnorePointer(
      ignoring: running,
      child: AnimatedOpacity(
        duration: springDuration(context, SpringCurve.defaultEffects),
        curve: SpringCurve.defaultEffects,
        opacity: running ? 0.6 : 1,
        child: section,
      ),
    );
  }

  List<(IconData, IconData, String)> _destinations(AppStrings strings) =>
      <(IconData, IconData, String)>[
        (Icons.album_outlined, Icons.album, strings.tabSetup),
        (Icons.graphic_eq_rounded, Icons.graphic_eq_rounded, strings.tabAudio),
        (Icons.grid_view_outlined, Icons.grid_view_rounded, strings.tabMenu),
        (Icons.play_circle_outline_rounded, Icons.play_circle, strings.tabTask),
      ];

  Widget _taskBadge(Widget icon) {
    final scheme = Theme.of(context).colorScheme;
    final running = _controller.isRunning;
    final problems = running || _controller.phase == TaskPhase.idle
        ? 0
        : _controller.problemCount;
    final label = problems > 99 ? '99+' : problems.toString();
    // Keep the destination mounted while just the badge pops in or out.
    return Stack(
      clipBehavior: Clip.none,
      children: [
        icon,
        PositionedDirectional(
          start: 16,
          top: -4,
          child: FadeScaleSwitch(
            child: running
                ? const Badge(key: ValueKey('running'), smallSize: 8)
                : problems > 0
                ? Badge(
                    key: ValueKey(label),
                    label: Text(label),
                    backgroundColor: scheme.tertiary,
                    textColor: scheme.onTertiary,
                  )
                : const SizedBox.shrink(),
          ),
        ),
      ],
    );
  }

  Widget _buildBar(AppStrings strings) {
    final running = _controller.isRunning;
    final items = _destinations(strings);
    return ExpressiveNavigationBar(
      selectedIndex: _index,
      onSelected: _selectTab,
      destinations: <ExpressiveDestination>[
        for (var index = 0; index < items.length; index++)
          ExpressiveDestination(
            enabled: !running || index == _taskIndex,
            icon: items[index].$1,
            selectedIcon: items[index].$2,
            label: items[index].$3,
            decorate: index == _taskIndex ? _taskBadge : null,
          ),
      ],
    );
  }

  Widget _buildRail(
    AppStrings strings, {
    required bool extended,
    required Color background,
    bool active = true,
  }) {
    final running = _controller.isRunning;
    final items = _destinations(strings);
    return ExpressiveNavigationRail(
      selectedIndex: _index,
      extended: extended,
      backgroundColor: background,
      onSelected: _selectTab,
      leading: _buildFab(
        strings,
        rail: true,
        extended: extended,
        active: active,
      ),
      destinations: <ExpressiveDestination>[
        for (var index = 0; index < items.length; index++)
          ExpressiveDestination(
            enabled: !running || index == _taskIndex,
            icon: items[index].$1,
            selectedIcon: items[index].$2,
            label: items[index].$3,
            decorate: index == _taskIndex ? _taskBadge : null,
          ),
      ],
    );
  }

  /// The build button. Morphs into a Split Button ("Resume" + Restart/Discard
  /// menu) when resumable unfinished progress is detected, and hides while a
  /// task runs because the task page owns the stop action.
  Widget _buildFab(
    AppStrings strings, {
    bool rail = false,
    bool extended = true,
    bool shown = true,
    bool active = true,
  }) {
    final running = _controller.isRunning;
    final busy = _buildFlow;
    final hasUnfinished = _controller.hasUnfinishedProgress;
    final icon = _checkingUnfinished
        ? const SizedBox.square(
            dimension: 24,
            child: ExpressiveLoadingIndicator(size: 24),
          )
        : const Icon(Icons.play_arrow_rounded, size: 28);
    final label = hasUnfinished ? strings.buildContinue : strings.actionBuild;
    final onPressed = busy
        ? null
        : (hasUnfinished
              ? () => _runBuildFlow(forcedAction: 'build_continue')
              : _startBuild);
    final splitMenuItems = hasUnfinished
        ? <ExpressiveSplitMenuItem>[
            ExpressiveSplitMenuItem(
              icon: Icons.replay_rounded,
              label: strings.buildRestart,
              onSelected: () => _runBuildFlow(forcedAction: 'build_restart'),
            ),
            ExpressiveSplitMenuItem(
              icon: Icons.delete_sweep_outlined,
              label: strings.discardAndCleanup,
              destructive: true,
              onSelected: _discardProgressAndCleanup,
            ),
          ]
        : null;
    return ExpressiveFab(
      icon: icon,
      label: label,
      onPressed: onPressed,
      extended: extended,
      rail: rail,
      visible: !running && shown,
      active: active,
      splitMenuItems: splitMenuItems,
    );
  }

  void _openSettings() {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        // The page's own entrance cascade has to play during the transition:
        // a snapshot would freeze it at its first frame and pop the content in
        // when the transition ends.
        allowSnapshotting: false,
        builder: (routeContext) => SettingsPage(
          controller: _controller,
          onOpenProfile: _openProfile,
          onSaveProfile: _saveProfile,
          onDiscardAndCleanup: _discardProgressAndCleanup,
          onOpenAbout: () => Navigator.of(routeContext).push(
            MaterialPageRoute<void>(
              allowSnapshotting: false,
              builder: (context) => AuthorCreditsPage(
                strings: _controller.strings,
                updateService: widget.updateService,
                platform: _controller.platform,
              ),
            ),
          ),
        ),
      ),
    );
  }

  Future<void> _confirmExit() async {
    final strings = _controller.strings;
    final confirmed = await showExpressiveDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        icon: const Icon(Icons.stop_circle_outlined),
        title: Text(strings.appTitle),
        content: Text(strings.runningConfirm),
        actions: <Widget>[
          SpringButton(
            builder: (states) => TextButton(
              statesController: states,
              onPressed: () => Navigator.of(dialogContext).pop(false),
              child: Text(strings.cancel),
            ),
          ),
          SpringButton(
            builder: (states) => FilledButton(
              statesController: states,
              onPressed: () => Navigator.of(dialogContext).pop(true),
              child: Text(strings.stopAndExit),
            ),
          ),
        ],
      ),
    );
    if (confirmed != true) {
      return;
    }
    await _controller.cancelAndWait();
    if (mounted) {
      await SystemNavigator.pop();
    }
  }

  Future<void> _startBuild() => _runBuildFlow();

  Future<void> _runBuildFlow({String? forcedAction}) async {
    if (_buildFlow || _controller.isRunning) {
      return;
    }
    HapticFeedback.mediumImpact();
    setState(() {
      _buildFlow = true;
      _checkingUnfinished = forcedAction == null;
    });
    try {
      var action = forcedAction ?? 'build';
      if (forcedAction == null) {
        final unfinished = await _controller.checkUnfinished();
        if (!mounted) {
          return;
        }
        setState(() => _checkingUnfinished = false);
        if (unfinished) {
          final choice = await showExpressiveDialog<RecoveryChoice>(
            context: context,
            barrierDismissible: true,
            builder: (dialogContext) =>
                _RecoveryDialog(strings: _controller.strings),
          );
          if (choice == null) {
            return;
          }
          action = choice == RecoveryChoice.continueBuild
              ? 'build_continue'
              : 'build_restart';
        }
      }
      final outcome = await _controller.runAction(action);
      if (!mounted) {
        return;
      }
      _reportOutcome(outcome);
      if (outcome == null) {
        return;
      }
      final cancelled = _controller.isCancelled || outcome.cancelled;
      if (outcome.ok && !cancelled) {
        _controller.setUnfinishedProgress(false);
        return;
      }
      final stillUnfinished = await _controller.checkUnfinished();
      if (!mounted || !stillUnfinished) {
        return;
      }
      _controller.setUnfinishedProgress(true);
      final detail = _controller.failureDetail(outcome);
      final keep = await showExpressiveDialog<bool>(
        context: context,
        barrierDismissible: false,
        builder: (dialogContext) => _RetentionDialog(
          strings: _controller.strings,
          cancelled: cancelled,
          error: detail,
        ),
      );
      if (keep == false) {
        final result = await _controller.discardProgressAndCleanup();
        if (mounted && !result.ok) {
          _showMessage(
            _controller.strings.discardAndCleanupFailed,
            error: true,
          );
        } else if (result.ok) {
          _controller.setUnfinishedProgress(false);
        }
      }
    } finally {
      if (mounted) {
        setState(() {
          _buildFlow = false;
          _checkingUnfinished = false;
        });
      }
    }
  }

  void _reportOutcome(TaskOutcome? outcome) {
    if (outcome == null) {
      return;
    }
    final strings = _controller.strings;
    if (_controller.isCancelled) {
      _showMessage('${strings.statusCancelled}: ${strings.cancelledHint}');
      return;
    }
    final prefix = outcome.ok ? strings.resultSuccess : _controller.statusText;
    final detail = outcome.message.isEmpty
        ? _controller.statusText
        : outcome.message;
    _showMessage('$prefix: $detail', error: !outcome.ok);
  }

  Future<void> _openProfile() async {
    try {
      final applied = await _controller.openProfileFromDevice();
      if (!mounted || !applied) {
        return;
      }
      _showMessage(_controller.strings.profileLoaded);
    } on FormatException {
      if (!mounted) {
        return;
      }
      _showMessage(_controller.strings.profileInvalid, error: true);
    } catch (_) {
      if (!mounted) {
        return;
      }
      _showMessage(_controller.strings.profileOpenFailed, error: true);
    }
  }

  Future<void> _saveProfile() async {
    try {
      final saved = await _controller.saveProfileToDevice();
      if (!mounted) {
        return;
      }
      _showMessage(
        saved
            ? _controller.strings.profileSaved
            : _controller.strings.profileSaveFailed,
        error: !saved,
      );
    } on FormatException catch (error) {
      if (mounted) _showMessage(error.message, error: true);
    } catch (_) {
      if (!mounted) {
        return;
      }
      _showMessage(_controller.strings.profileSaveFailed, error: true);
    }
  }

  Future<void> _discardProgressAndCleanup() async {
    if (_controller.isRunning) {
      return;
    }
    final strings = _controller.strings;
    final confirmed = await showExpressiveDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        icon: const Icon(Icons.delete_sweep_outlined),
        title: Text(strings.discardAndCleanup),
        content: Text(strings.discardAndCleanupBody),
        actions: <Widget>[
          SpringButton(
            builder: (states) => TextButton(
              statesController: states,
              onPressed: () => Navigator.of(dialogContext).pop(false),
              child: Text(strings.cancel),
            ),
          ),
          SpringButton(
            builder: (states) => FilledButton(
              statesController: states,
              style: FilledButton.styleFrom(
                backgroundColor: Theme.of(dialogContext).colorScheme.error,
                foregroundColor: Theme.of(dialogContext).colorScheme.onError,
              ),
              onPressed: () => Navigator.of(dialogContext).pop(true),
              child: Text(strings.discardAndCleanupAction),
            ),
          ),
        ],
      ),
    );
    if (confirmed != true || !mounted) {
      return;
    }
    final result = await _controller.discardProgressAndCleanup();
    if (!mounted) {
      return;
    }
    if (!result.ok) {
      _showMessage(
        result.error.isEmpty
            ? strings.discardAndCleanupFailed
            : '${strings.discardAndCleanupFailed}: ${result.error}',
        error: true,
      );
      return;
    }
    if (!result.progressDiscarded) {
      // No unfinished task existed; only the rebuildable internal caches were
      // cleaned. Never claim that a progress workspace was deleted.
      if (result.deleted.isEmpty) {
        _showMessage(strings.cleanupInternalCachesNothing);
        return;
      }
      _showMessage(
        strings.cleanupInternalCachesDone(_formatBytes(result.freedBytes)),
      );
      return;
    }
    if (result.deleted.isEmpty) {
      _showMessage(strings.discardAndCleanupNothing);
      return;
    }
    _showMessage(
      strings.discardAndCleanupDone(_formatBytes(result.freedBytes)),
    );
  }

  String _formatBytes(int bytes) {
    if (bytes >= 1024 * 1024 * 1024) {
      return '${(bytes / (1024 * 1024 * 1024)).toStringAsFixed(1)} GB';
    }
    if (bytes >= 1024 * 1024) {
      return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
    }
    if (bytes >= 1024) {
      return '${(bytes / 1024).toStringAsFixed(1)} KB';
    }
    return '${bytes.toString()} B';
  }

  void _showMessage(String text, {bool error = false}) {
    final messenger = ScaffoldMessenger.maybeOf(context);
    if (messenger == null) {
      return;
    }
    final scheme = Theme.of(context).colorScheme;
    messenger.hideCurrentSnackBar();
    messenger.showSnackBar(
      SnackBar(
        content: Row(
          children: <Widget>[
            Icon(
              error ? Icons.error_outline_rounded : Icons.check_circle_outline,
              color: error ? scheme.onErrorContainer : scheme.inversePrimary,
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                text,
                style: TextStyle(color: error ? scheme.onErrorContainer : null),
              ),
            ),
          ],
        ),
        backgroundColor: error ? scheme.errorContainer : null,
      ),
    );
  }
}

/// Slide the bar and rail from their respective edges. Only the destination
/// layout accepts focus and taps while both sets of controls are visible.
class _NavigationTransition extends StatelessWidget {
  const _NavigationTransition({
    required this.active,
    required this.amount,
    required this.child,
    this.axis,
  });

  final bool active;
  final double amount;
  final Widget child;
  final Axis? axis;

  @override
  Widget build(BuildContext context) {
    final rail = axis == Axis.horizontal;
    return ExcludeFocus(
      excluding: !active,
      child: ExcludeSemantics(
        excluding: !active,
        child: IgnorePointer(
          ignoring: !active,
          child: Opacity(
            opacity: amount,
            child: axis == null
                ? child
                : ClipRect(
                    clipBehavior: amount == 1 ? Clip.none : Clip.hardEdge,
                    child: Align(
                      alignment: rail
                          ? AlignmentDirectional.centerEnd
                          : Alignment.topCenter,
                      widthFactor: rail ? amount : null,
                      heightFactor: rail ? null : amount,
                      child: child,
                    ),
                  ),
          ),
        ),
      ),
    );
  }
}

/// The page stays mounted when the navigation rail appears or disappears.
class _PageSurface extends StatelessWidget {
  const _PageSurface({
    required this.amount,
    required this.bottomInset,
    required this.child,
  });

  final double amount;
  final double bottomInset;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final media = MediaQuery.of(context).removePadding(removeBottom: true);
    final rtl = Directionality.of(context) == TextDirection.rtl;
    final endInset = rtl ? media.padding.left : media.padding.right;
    // Transfer the status and trailing edge insets from the inner page to the
    // rounded surface when the navigation rail is active.
    // Scaffold already reserves the visible portion of the bottom bar.
    final top = media.padding.top * amount;
    final wide = media.removePadding(
      removeLeft: true,
      removeRight: true,
      removeTop: true,
    );
    return Padding(
      padding: EdgeInsetsDirectional.fromSTEB(
        0,
        top + 8 * amount,
        (8 + endInset) * amount,
        (8 + bottomInset) * amount,
      ),
      child: ClipRRect(
        clipBehavior: amount == 0 ? Clip.none : Clip.antiAlias,
        borderRadius: BorderRadius.circular(28 * amount),
        child: ColoredBox(
          color: Theme.of(context).colorScheme.surfaceContainer,
          child: MediaQuery(
            data: media.copyWith(
              padding: EdgeInsets.lerp(media.padding, wide.padding, amount),
              viewPadding: EdgeInsets.lerp(
                media.viewPadding,
                wide.viewPadding,
                amount,
              ),
            ),
            child: child,
          ),
        ),
      ),
    );
  }
}

class _RecoveryDialog extends StatelessWidget {
  const _RecoveryDialog({required this.strings});

  final AppStrings strings;

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      icon: const Icon(Icons.history_rounded),
      title: Text(strings.unfinishedTitle),
      content: Text(strings.unfinishedBody),
      actionsOverflowButtonSpacing: 4,
      actions: <Widget>[
        SpringButton(
          builder: (states) => TextButton(
            statesController: states,
            onPressed: () => Navigator.of(context).pop(),
            child: Text(strings.cancel),
          ),
        ),
        SpringButton(
          builder: (states) => FilledButton.tonal(
            statesController: states,
            onPressed: () =>
                Navigator.of(context).pop(RecoveryChoice.restartBuild),
            child: Text(strings.buildRestart),
          ),
        ),
        SpringButton(
          builder: (states) => FilledButton(
            statesController: states,
            onPressed: () =>
                Navigator.of(context).pop(RecoveryChoice.continueBuild),
            child: Text(strings.buildContinue),
          ),
        ),
      ],
    );
  }
}

class _RetentionDialog extends StatelessWidget {
  const _RetentionDialog({
    required this.strings,
    required this.cancelled,
    required this.error,
  });

  final AppStrings strings;
  final bool cancelled;
  final String error;

  @override
  Widget build(BuildContext context) {
    return AlertDialog(
      icon: Icon(
        cancelled ? Icons.stop_circle_outlined : Icons.error_outline_rounded,
      ),
      title: Text(
        cancelled
            ? strings.retentionCancelledTitle
            : strings.retentionFailedTitle,
      ),
      content: SingleChildScrollView(
        child: Text(
          cancelled
              ? strings.retentionCancelledBody
              : strings.retentionFailedBody(error),
        ),
      ),
      actions: <Widget>[
        SpringButton(
          builder: (states) => FilledButton.tonal(
            statesController: states,
            onPressed: () => Navigator.of(context).pop(false),
            child: Text(strings.deleteProgress),
          ),
        ),
        SpringButton(
          builder: (states) => FilledButton(
            statesController: states,
            onPressed: () => Navigator.of(context).pop(true),
            child: Text(strings.keepProgress),
          ),
        ),
      ],
    );
  }
}
