import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../localization/app_strings.dart';
import '../services/platform_service.dart';
import '../services/update_service.dart';
import '../theme/app_theme.dart';
import 'widgets/adaptive_page_columns.dart';
import 'widgets/app_logo.dart';
import 'widgets/expressive.dart';
import 'widgets/motion.dart';
import 'widgets/page_header.dart';
import 'widgets/spring_button.dart';

/// Visible name of a bundled license file: the file name without its
/// extension, so entries read as `LICENSE` instead of `LICENSE.txt`.
String licenseTitle(String asset) {
  final name = asset.split('/').last;
  final dot = name.lastIndexOf('.');
  return dot > 0 ? name.substring(0, dot) : name;
}

/// Whether [asset] is a license or notice body that should reflow to the window
/// width.
///
/// LICENSE, FFMPEG-LICENSE, and the NOTICE files contain hard-wrapped license
/// prose whose in-paragraph line breaks are formatting rather than content.
/// The third-party summary files use line breaks as structure (indented items,
/// one fact per line) and stay as written.
bool reflowsLicenseText(String asset) =>
    asset.endsWith('/LICENSE.txt') ||
    asset.endsWith('/FFMPEG-LICENSE.txt') ||
    asset.endsWith('/NOTICE-Image.txt') ||
    asset.endsWith('/NOTICE-Menu.txt');

final RegExp _licenseRuleOrBanner = RegExp(r'^([=-])\1{2,}$|^---\s.+\s---$');
final RegExp _licenseBulletItem = RegExp(r'^[*•-]\s+');
final RegExp _licenseOrderedItem = RegExp(r'^(?:\d+\.\s+|\([a-z]\)\s+)');

/// Reflows bundled license and notice text for the window it is shown in.
///
/// License and notice files ship with hard line breaks inside each paragraph,
/// which pins the text to the file's own width instead of letting it wrap to
/// the screen. Blank lines still separate paragraphs, while structural dividers,
/// section banners, and list/clause starts keep their line boundaries; every
/// other in-paragraph break is dropped so prose reflows to the screen width.
String reflowLicenseText(String text) {
  final blocks = <String>[];
  final blockLines = <String>[];
  final current = <String>[];

  void flushCurrent() {
    if (current.isNotEmpty) {
      blockLines.add(current.join(' '));
      current.clear();
    }
  }

  void flushBlock() {
    flushCurrent();
    if (blockLines.isNotEmpty) {
      blocks.add(blockLines.join('\n'));
      blockLines.clear();
    }
  }

  for (final line in text.split('\n')) {
    final words = line.trim();
    if (words.isEmpty) {
      flushBlock();
      continue;
    }
    if (_licenseRuleOrBanner.hasMatch(words)) {
      flushCurrent();
      blockLines.add(words);
      continue;
    }
    if (current.isNotEmpty) {
      final prev = current.last;
      if (_licenseBulletItem.hasMatch(words)) {
        flushCurrent();
      } else if (_licenseOrderedItem.hasMatch(words) &&
          (prev.endsWith('.') ||
              prev.endsWith(':') ||
              prev.endsWith(';') ||
              prev.endsWith('; and') ||
              prev.endsWith('; or'))) {
        flushCurrent();
      }
    }
    current.add(words);
  }
  flushBlock();
  return blocks.join('\n\n');
}

/// Author, project and offline license information bundled with the app.
///
/// The manual check shows its result in a dialog, with a download action only
/// for a newer release.
class AuthorCreditsPage extends StatefulWidget {
  const AuthorCreditsPage({
    super.key,
    required this.strings,
    this.updateService,
    this.platform,
  });

  final AppStrings strings;
  final UpdateService? updateService;

  /// Opens the project homepage; without it the link can still be copied.
  final PlatformService? platform;

  static const String projectUrl =
      'https://github.com/Yuzuriha03/DVD-Audio-Maker';

  static const String appIconAsset = 'assets/branding/app_icon.png';

  static const String ffmpegAsset = 'assets/licenses/FFMPEG-LICENSE.txt';

  static const List<String> licenseAssets = <String>[
    'assets/licenses/LICENSE.txt',
    'assets/licenses/THIRD-PARTY.txt',
    'assets/licenses/THIRD-PARTY.en.txt',
    'assets/licenses/NOTICE-Image.txt',
    'assets/licenses/NOTICE-Menu.txt',
  ];

  @override
  State<AuthorCreditsPage> createState() => _AuthorCreditsPageState();
}

class _AuthorCreditsPageState extends State<AuthorCreditsPage> {
  final GlobalKey _updateCheckKey = GlobalKey();
  AppVersion? _appVersion;
  bool _checking = false;

  @override
  void initState() {
    super.initState();
    final service = widget.updateService;
    if (service == null) {
      return;
    }
    _appVersion = service.appVersion;
    if (_appVersion != null) return;
    service.loadCurrentVersion().then((_) {
      if (!mounted) {
        return;
      }
      setState(() => _appVersion = service.appVersion);
    });
  }

  void _openLicense(String asset) {
    Navigator.of(context).push(
      MaterialPageRoute<void>(
        allowSnapshotting: false,
        builder: (context) => LicenseTextPage(asset: asset),
      ),
    );
  }

  Future<void> _openProject() async {
    var opened = false;
    try {
      opened = await widget.platform?.openProjectHome() ?? false;
    } catch (_) {
      opened = false;
    }
    if (!opened) {
      await _copyProjectLink();
    }
  }

  Future<void> _copyProjectLink() async {
    await Clipboard.setData(
      const ClipboardData(text: AuthorCreditsPage.projectUrl),
    );
    if (!mounted) {
      return;
    }
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(widget.strings.linkCopied)));
  }

  Future<void> _scrollToUpdateCheck() async {
    final targetContext = _updateCheckKey.currentContext;
    if (targetContext == null || !targetContext.mounted) {
      return;
    }
    final duration = springDuration(context, SpringCurve.slowEffects);
    await Scrollable.ensureVisible(
      targetContext,
      alignment: 0.5,
      duration: duration,
      curve: duration == Duration.zero
          ? Curves.linear
          : SpringCurve.slowEffects,
    );
  }

  Future<void> _onVersionPillTap() async {
    final service = widget.updateService;
    if (service == null) {
      return;
    }
    HapticFeedback.selectionClick();
    final scrollFuture = _scrollToUpdateCheck();
    final canStartCheck =
        !_checking &&
        !service.isDownloading &&
        service.downloadPhase == UpdateDownloadPhase.idle;
    if (canStartCheck) {
      await _check(beforeDialog: scrollFuture);
    } else {
      await scrollFuture;
    }
  }

  Future<void> _check({Future<void>? beforeDialog}) async {
    final service = widget.updateService;
    if (service == null || _checking) {
      return;
    }
    setState(() => _checking = true);
    final result = await service.check(manual: true);
    if (beforeDialog != null) {
      await beforeDialog;
    }
    if (!mounted) {
      return;
    }
    // Manual checks always report through a dialog and never post a system
    // notification, Toast or SnackBar. The automatic path stays silent unless
    // a downloadable new version exists.
    setState(() => _checking = false);
    await _showResultDialog(result);
  }

  Future<void> _showResultDialog(UpdateCheckResult result) async {
    final strings = widget.strings;
    switch (result.outcome) {
      case UpdateCheckOutcome.updateAvailable:
        await showExpressiveDialog<void>(
          context: context,
          builder: (dialogContext) => AlertDialog(
            icon: const Icon(Icons.system_update_rounded),
            title: Text(strings.updateNotificationTitle),
            content: Text(strings.updateAvailable(result.version)),
            actions: <Widget>[
              SpringButton(
                builder: (states) => TextButton(
                  statesController: states,
                  onPressed: () => Navigator.of(dialogContext).pop(),
                  child: Text(strings.updateClose),
                ),
              ),
              SpringButton(
                builder: (states) => FilledButton(
                  statesController: states,
                  onPressed: () async {
                    Navigator.of(dialogContext).pop();
                    final service = widget.updateService;
                    if (service != null) {
                      await service.startDownload(result, strings);
                    }
                  },
                  child: Text(strings.updateDownload),
                ),
              ),
            ],
          ),
        );
        return;
      case UpdateCheckOutcome.upToDate:
        final version =
            widget.updateService?.currentVersion ?? _versionLabel ?? '';
        await _infoDialog(
          strings.updateCheck,
          strings.updateUpToDate(version),
          Icons.verified_rounded,
        );
        return;
      case UpdateCheckOutcome.networkFailed:
        await _infoDialog(
          strings.updateCheck,
          strings.updateNetworkFailed,
          Icons.wifi_off_rounded,
        );
        return;
      case UpdateCheckOutcome.failed:
        await _infoDialog(
          strings.updateCheck,
          strings.updateCheckFailed,
          Icons.error_outline_rounded,
        );
        return;
    }
  }

  Future<void> _infoDialog(String title, String message, IconData icon) {
    return showExpressiveDialog<void>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        icon: Icon(icon),
        title: Text(title),
        content: Text(message),
        actions: <Widget>[
          SpringButton(
            builder: (states) => TextButton(
              statesController: states,
              onPressed: () => Navigator.of(dialogContext).pop(),
              child: Text(widget.strings.updateClose),
            ),
          ),
        ],
      ),
    );
  }

  String? get _versionLabel {
    final version = _appVersion;
    if (version == null) {
      return null;
    }
    final build = version.buildNumber;
    return build > 0 ? '${version.version} ($build)' : version.version;
  }

  @override
  Widget build(BuildContext context) {
    final strings = widget.strings;
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    final service = widget.updateService;
    final versionLabel = _versionLabel;
    final heroCard = _Hero(
      title: strings.appTitle,
      tagline: strings.appTagline,
      version: versionLabel,
      onVersionTap: service == null ? null : _onVersionPillTap,
    );
    final developerGroup = SettingsGroup(
      title: strings.developer,
      children: <Widget>[
        Padding(
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Row(
                children: <Widget>[
                  ShapeIcon(
                    icon: Icons.person_rounded,
                    size: 52,
                    shape: MaterialShapes.cookie9Sided,
                    background: scheme.tertiaryContainer,
                    foreground: scheme.onTertiaryContainer,
                  ),
                  const SizedBox(width: 16),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Text('Yuzuriha03', style: theme.textTheme.titleLarge),
                        Text(
                          strings.authorRole,
                          style: theme.textTheme.bodyMedium?.copyWith(
                            color: scheme.onSurfaceVariant,
                          ),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              Text(strings.authorBio, style: theme.textTheme.bodyLarge),
            ],
          ),
        ),
        SettingTile(
          icon: Icons.code_rounded,
          title: strings.projectHome,
          subtitle: AuthorCreditsPage.projectUrl,
          onTap: _openProject,
          trailing: SpringButton.icon(
            builder: (states) => IconButton(
              statesController: states,
              tooltip: strings.copyLink,
              onPressed: _copyProjectLink,
              icon: const Icon(Icons.link_rounded),
            ),
          ),
        ),
      ],
    );
    final appInfoGroup = SettingsGroup(
      title: strings.appInfo,
      children: <Widget>[
        SettingTile(
          icon: Icons.info_outline_rounded,
          title: strings.appInfo,
          subtitle: versionLabel == null
              ? 'DVD-Audio Maker'
              : 'DVD-Audio Maker · v$versionLabel',
        ),
        if (service != null)
          AnimatedBuilder(
            animation: service,
            builder: (context, _) {
              final phase = service.downloadPhase;
              final downloading = service.isDownloading;
              final readyToInstall =
                  phase == UpdateDownloadPhase.ready ||
                  phase == UpdateDownloadPhase.permissionRequired ||
                  phase == UpdateDownloadPhase.installing;
              final failed = phase == UpdateDownloadPhase.failed;
              final progress = service.downloadProgress;
              final downloadVersion = service.downloadVersion ?? '';
              final String? subtitle;
              final VoidCallback? action;
              final String actionTooltip;
              final IconData actionIcon;
              if (_checking) {
                subtitle = strings.updateChecking;
                action = null;
                actionTooltip = strings.updateCheck;
                actionIcon = Icons.refresh_rounded;
              } else if (phase == UpdateDownloadPhase.verifying) {
                subtitle = strings.updateVerifying(downloadVersion);
                action = null;
                actionTooltip = strings.updateCheck;
                actionIcon = Icons.refresh_rounded;
              } else if (downloading) {
                final pct =
                    progress != null ? ' ${(progress * 100).round()}%' : '';
                subtitle = '${strings.updateDownloading(downloadVersion)}$pct';
                action = null;
                actionTooltip = strings.updateCheck;
                actionIcon = Icons.refresh_rounded;
              } else if (phase == UpdateDownloadPhase.permissionRequired) {
                subtitle = strings.updatePermissionRequired;
                action = () => service.installDownloadedUpdate();
                actionTooltip = strings.updateInstall;
                actionIcon = Icons.install_mobile_rounded;
              } else if (readyToInstall) {
                subtitle = strings.updateReadyText(downloadVersion);
                action = () => service.installDownloadedUpdate();
                actionTooltip = strings.updateInstall;
                actionIcon = Icons.install_mobile_rounded;
              } else if (failed) {
                subtitle = strings.updateDownloadFailed;
                action = () => service.retryDownload(strings);
                actionTooltip = strings.updateRetry;
                actionIcon = Icons.refresh_rounded;
              } else {
                subtitle = versionLabel == null
                    ? null
                    : strings.updateCurrentVersion(versionLabel);
                action = _check;
                actionTooltip = strings.updateCheck;
                actionIcon = Icons.refresh_rounded;
              }
              return SettingTile(
                key: _updateCheckKey,
                icon: Icons.system_update_outlined,
                title: strings.updateCheck,
                subtitle: subtitle,
                onTap: action,
                trailing: SizedBox.square(
                  dimension: 48,
                  child: FadeScaleSwitch(
                    child: _checking || downloading
                        ? const ExpressiveLoadingIndicator(size: 32)
                        : SpringButton.icon(
                            builder: (states) => IconButton.filledTonal(
                              statesController: states,
                              tooltip: actionTooltip,
                              onPressed: action,
                              icon: Icon(actionIcon),
                            ),
                          ),
                  ),
                ),
              );
            },
          ),
      ],
    );
    final licensesGroup = SettingsGroup(
      title: strings.bundledLicenses,
      children: <Widget>[
        SettingTile(
          icon: Icons.flutter_dash,
          title: strings.flutterLicenses,
          trailing: const Icon(Icons.chevron_right_rounded),
          onTap: () => showLicensePage(
            context: context,
            applicationName: strings.appTitle,
            applicationVersion: versionLabel,
            applicationIcon: Padding(
              padding: const EdgeInsets.all(12),
              child: ExpressiveAppLogo(
                size: 64,
                semanticLabel: strings.appTitle,
              ),
            ),
          ),
        ),
        SettingTile(
          icon: Icons.movie_outlined,
          title: strings.ffmpegLicenses,
          trailing: const Icon(Icons.chevron_right_rounded),
          onTap: () => _openLicense(AuthorCreditsPage.ffmpegAsset),
        ),
        for (final asset in AuthorCreditsPage.licenseAssets)
          SettingTile(
            icon: Icons.article_outlined,
            title: licenseTitle(asset),
            trailing: const Icon(Icons.chevron_right_rounded),
            onTap: () => _openLicense(asset),
          ),
      ],
    );

    return Scaffold(
      backgroundColor: scheme.surfaceContainer,
      body: NotificationListener<ScrollEndNotification>(
        onNotification: (notification) => PageHeader.snapScrollEnd(
          context,
          notification,
          hasSubtitle: false,
          hasLeading: true,
        ),
        child: CustomScrollView(
          slivers: <Widget>[
            PageHeader(
              implyLeading: true,
              background: scheme.surfaceContainer,
              title: strings.authorCredits,
            ),
            SliverPadding(
              padding: EdgeInsets.fromLTRB(
                16 + MediaQuery.paddingOf(context).left,
                8,
                16 + MediaQuery.paddingOf(context).right,
                28 + MediaQuery.paddingOf(context).bottom,
              ),
              sliver: SliverToBoxAdapter(
                child: AdaptivePageColumns(
                  secondLeadingIndex: 2,
                  children: <Widget>[
                    heroCard,
                    developerGroup,
                    appInfoGroup,
                    licensesGroup,
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Hero extends StatelessWidget {
  const _Hero({
    required this.title,
    required this.tagline,
    this.version,
    this.onVersionTap,
  });

  final String title;
  final String tagline;
  final String? version;
  final VoidCallback? onVersionTap;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;
    return Container(
      padding: const EdgeInsets.fromLTRB(20, 28, 20, 24),
      decoration: BoxDecoration(
        color: scheme.primaryContainer,
        borderRadius: BorderRadius.circular(36),
      ),
      child: Column(
        children: <Widget>[
          DecoratedBox(
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(28),
              boxShadow: <BoxShadow>[
                BoxShadow(
                  color: scheme.shadow.withAlpha(60),
                  blurRadius: 18,
                  offset: const Offset(0, 8),
                ),
              ],
            ),
            child: ExpressiveAppLogo(
              size: 104,
              semanticLabel: title,
              interactive: true,
            ),
          ),
          const SizedBox(height: 18),
          Text(
            title,
            textAlign: TextAlign.center,
            style: theme.textTheme.headlineMedium?.copyWith(
              color: scheme.onPrimaryContainer,
            ),
          ),
          const SizedBox(height: 4),
          Text(
            tagline,
            textAlign: TextAlign.center,
            style: theme.textTheme.bodyLarge?.copyWith(
              color: scheme.onPrimaryContainer.withAlpha(204),
            ),
          ),
          AnimatedReveal(
            visible: version != null,
            child: onVersionTap == null
                ? Container(
                    margin: const EdgeInsets.only(top: 14),
                    padding: const EdgeInsets.symmetric(
                      horizontal: 14,
                      vertical: 6,
                    ),
                    decoration: BoxDecoration(
                      color: scheme.primary,
                      borderRadius: BorderRadius.circular(999),
                    ),
                    child: Text(
                      'v$version',
                      style: theme.textTheme.labelLarge?.copyWith(
                        color: scheme.onPrimary,
                      ),
                    ),
                  )
                : Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: SpringButton(
                      builder: (states) => FilledButton(
                        key: const ValueKey('about-version-pill'),
                        statesController: states,
                        onPressed: onVersionTap,
                        style: FilledButton.styleFrom(
                          backgroundColor: scheme.primary,
                          foregroundColor: scheme.onPrimary,
                          minimumSize: Size.zero,
                          padding: const EdgeInsets.symmetric(
                            horizontal: 14,
                            vertical: 6,
                          ),
                          tapTargetSize: MaterialTapTargetSize.padded,
                          textStyle: theme.textTheme.labelLarge,
                        ),
                        child: Text('v$version'),
                      ),
                    ),
                  ),
          ),
        ],
      ),
    );
  }
}

class LicenseTextPage extends StatefulWidget {
  const LicenseTextPage({super.key, required this.asset});

  final String asset;

  @override
  State<LicenseTextPage> createState() => _LicenseTextPageState();
}

class _LicenseTextPageState extends State<LicenseTextPage> {
  AssetBundle? _bundle;
  late Future<String> _text;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final bundle = DefaultAssetBundle.of(context);
    if (_bundle != bundle) {
      _bundle = bundle;
      _text = _load(bundle, widget.asset);
    }
  }

  @override
  void didUpdateWidget(LicenseTextPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.asset != oldWidget.asset) {
      _text = _load(DefaultAssetBundle.of(context), widget.asset);
    }
  }

  Future<String> _load(AssetBundle bundle, String asset) async {
    final text = await bundle.loadString(asset);
    return reflowsLicenseText(asset) ? reflowLicenseText(text) : text;
  }

  Widget _licenseSliver(BuildContext context, AsyncSnapshot<String> snapshot) {
    Widget wrap(Widget child) =>
        SliverToBoxAdapter(child: FadeThroughSwap(child: child));

    // Only the loader needs the remaining height. Reuse the completed sliver
    // as the scroll offset changes, even for very long licenses.
    final bottom = MediaQuery.paddingOf(context).bottom;
    final style = Theme.of(context).textTheme.bodySmall
        ?.copyWith(height: 1.55, fontFamily: 'monospace');
    final content = snapshot.connectionState == ConnectionState.done
        ? wrap(
            Padding(
              key: ValueKey(widget.asset),
              padding: const EdgeInsets.only(top: 8, bottom: 24),
              child: snapshot.hasError
                  ? Text(snapshot.error.toString())
                  : SelectionArea(
                      child: Text(snapshot.requireData, style: style),
                    ),
            ),
          )
        : null;
    return SliverLayoutBuilder(
      builder: (context, constraints) {
        if (content != null) return content;
        final available = constraints.remainingPaintExtent - bottom;
        return wrap(
          SizedBox(
            height: available.clamp(0.0, double.infinity),
            child: const Center(child: ExpressiveLoadingIndicator()),
          ),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final background = theme.colorScheme.surfaceContainer;
    final media = MediaQuery.of(context);
    final insets = media.padding;
    return Scaffold(
      backgroundColor: background,
      body: NotificationListener<ScrollEndNotification>(
        onNotification: (notification) => PageHeader.snapScrollEnd(
          context,
          notification,
          hasSubtitle: false,
          hasLeading: true,
        ),
        // The thumb stays on the window edge. The header and text still
        // use the original safe insets inside the scrollable.
        child: MediaQuery.removePadding(
          context: context,
          removeLeft: true,
          removeRight: true,
          removeTop: true,
          removeBottom: true,
          child: Scrollbar(
            child: MediaQuery(
              data: media,
              child: CustomScrollView(
                slivers: [
                  SliverSafeArea(
                    top: false,
                    bottom: false,
                    sliver: PageHeader(
                      title: licenseTitle(widget.asset),
                      implyLeading: true,
                      background: background,
                    ),
                  ),
                  SliverPadding(
                    padding: EdgeInsets.only(
                      left: 18 + insets.left,
                      right: 18 + insets.right,
                      bottom: insets.bottom,
                    ),
                    sliver: FutureBuilder<String>(
                      future: _text,
                      builder: _licenseSliver,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
