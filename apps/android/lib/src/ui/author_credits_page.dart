import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../localization/app_strings.dart';
import '../services/platform_service.dart';
import '../services/update_service.dart';
import 'widgets/expressive.dart';
import 'widgets/motion.dart';
import 'widgets/page_header.dart';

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
  AppVersion? _appVersion;
  bool _checking = false;

  @override
  void initState() {
    super.initState();
    final service = widget.updateService;
    if (service == null) {
      return;
    }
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
    ScaffoldMessenger.of(
      context,
    ).showSnackBar(SnackBar(content: Text(widget.strings.linkCopied)));
  }

  Future<void> _check() async {
    final service = widget.updateService;
    if (service == null || _checking) {
      return;
    }
    setState(() => _checking = true);
    final result = await service.check(manual: true);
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
        await showDialog<void>(
          context: context,
          builder: (dialogContext) => AlertDialog(
            icon: const Icon(Icons.system_update_rounded),
            title: Text(strings.updateNotificationTitle),
            content: Text(strings.updateAvailable(result.version)),
            actions: <Widget>[
              TextButton(
                onPressed: () => Navigator.of(dialogContext).pop(),
                child: Text(strings.updateClose),
              ),
              FilledButton(
                onPressed: () async {
                  Navigator.of(dialogContext).pop();
                  final service = widget.updateService;
                  if (service != null) {
                    await service.openDownload(result.downloadUrl);
                  }
                },
                child: Text(strings.updateDownload),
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
    return showDialog<void>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        icon: Icon(icon),
        title: Text(title),
        content: Text(message),
        actions: <Widget>[
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(),
            child: Text(widget.strings.updateClose),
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
          trailing: IconButton(
            tooltip: strings.copyLink,
            onPressed: _copyProjectLink,
            icon: const Icon(Icons.link_rounded),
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
          SettingTile(
            icon: Icons.system_update_outlined,
            title: strings.updateCheck,
            subtitle: _checking
                ? strings.updateChecking
                : versionLabel == null
                ? null
                : strings.updateCurrentVersion(versionLabel),
            onTap: _checking ? null : _check,
            trailing: _checking
                ? const ExpressiveLoadingIndicator(size: 32)
                : IconButton.filledTonal(
                    tooltip: strings.updateCheck,
                    onPressed: _check,
                    icon: const Icon(Icons.refresh_rounded),
                  ),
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
              child: ClipRRect(
                borderRadius: BorderRadius.circular(16),
                child: Image.asset(
                  AuthorCreditsPage.appIconAsset,
                  width: 64,
                  height: 64,
                ),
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
                16,
                8,
                16,
                28 + MediaQuery.paddingOf(context).bottom,
              ),
              sliver: SliverToBoxAdapter(
                child: LayoutBuilder(
                  builder: (context, constraints) {
                    if (constraints.maxWidth >= 860) {
                      return Center(
                        child: ConstrainedBox(
                          constraints: const BoxConstraints(maxWidth: 1200),
                          child: Row(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: <Widget>[
                              Expanded(
                                flex: 5,
                                child: StaggeredEntrance(
                                  children: <Widget>[
                                    heroCard,
                                    groupGap,
                                    appInfoGroup,
                                  ],
                                ),
                              ),
                              const SizedBox(width: 24),
                              Expanded(
                                flex: 6,
                                child: StaggeredEntrance(
                                  children: <Widget>[
                                    developerGroup,
                                    groupGap,
                                    licensesGroup,
                                  ],
                                ),
                              ),
                            ],
                          ),
                        ),
                      );
                    }
                    return PageColumn(
                      children: <Widget>[
                        heroCard,
                        groupGap,
                        developerGroup,
                        groupGap,
                        appInfoGroup,
                        groupGap,
                        licensesGroup,
                      ],
                    );
                  },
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
  const _Hero({required this.title, required this.tagline, this.version});

  final String title;
  final String tagline;
  final String? version;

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
            child: ClipRRect(
              borderRadius: BorderRadius.circular(28),
              child: Image.asset(
                AuthorCreditsPage.appIconAsset,
                width: 104,
                height: 104,
                semanticLabel: title,
              ),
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
          if (version != null) ...<Widget>[
            const SizedBox(height: 14),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 6),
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
            ),
          ],
        ],
      ),
    );
  }
}

class LicenseTextPage extends StatelessWidget {
  const LicenseTextPage({super.key, required this.asset});

  final String asset;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final insets = MediaQuery.paddingOf(context);
    return Scaffold(
      appBar: AppBar(title: Text(licenseTitle(asset))),
      body: FutureBuilder<String>(
        future: rootBundle.loadString(asset),
        builder: (context, snapshot) {
          if (snapshot.hasError) {
            return Center(child: Text(snapshot.error.toString()));
          }
          final text = snapshot.data;
          if (text == null) {
            return const Center(child: ExpressiveLoadingIndicator());
          }
          final body = reflowsLicenseText(asset) ? reflowLicenseText(text) : text;
          return SelectionArea(
            // The scrollbar belongs to the screen edge: Material insets the
            // thumb by MediaQuery.padding, which on a wide screen (side
            // navigation bar, cutout) would pull it away from that edge, so
            // the text takes those insets instead.
            child: MediaQuery.removePadding(
              context: context,
              removeLeft: true,
              removeRight: true,
              removeTop: true,
              removeBottom: true,
              child: Scrollbar(
                child: SizedBox(
                  // A single-child scroll view shrinks to its child's width,
                  // and license text is only as wide as its longest line: on
                  // a wide screen that would leave the scrollbar short of the
                  // screen edge. Filling the width keeps it on the edge.
                  width: double.infinity,
                  child: SingleChildScrollView(
                    padding: EdgeInsets.fromLTRB(
                      18 + insets.left,
                      8,
                      18 + insets.right,
                      24 + insets.bottom,
                    ),
                    child: Text(
                      body,
                      style: theme.textTheme.bodySmall?.copyWith(
                        height: 1.55,
                        fontFamily: 'monospace',
                      ),
                    ),
                  ),
                ),
              ),
            ),
          );
        },
      ),
    );
  }
}
