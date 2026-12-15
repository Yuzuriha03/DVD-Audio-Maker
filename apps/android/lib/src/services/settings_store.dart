import 'dart:convert';

import 'package:shared_preferences/shared_preferences.dart';

import '../models/app_settings.dart';
import '../models/profile_catalog.dart';

/// Persists the editable form state with `shared_preferences`.
class SettingsStore {
  SettingsStore(this._preferences);

  final SharedPreferences _preferences;

  static const String _deliveryCleanupPendingKey = 'delivery_cleanup_pending';
  static const String _deliveryCleanupDetailKey = 'delivery_cleanup_detail';

  /// Whether a delivered task still needs the shared finish retried.
  bool loadDeliveryCleanupPending() =>
      _preferences.getBool(_deliveryCleanupPendingKey) ?? false;

  String loadDeliveryCleanupDetail() =>
      _preferences.getString(_deliveryCleanupDetailKey) ?? '';

  Future<void> saveDeliveryCleanupPending(
    bool pending, {
    String detail = '',
  }) async {
    await _preferences.setBool(_deliveryCleanupPendingKey, pending);
    await _preferences.setString(
      _deliveryCleanupDetailKey,
      pending ? detail : '',
    );
  }

  static Future<SettingsStore> open() async {
    return SettingsStore(await SharedPreferences.getInstance());
  }

  AppSettings load() {
    final settings = AppSettings();

    final language = _preferences.getString('language');
    final catalog = ProfileCatalog.instance;
    if (language != null && catalog.languages.contains(language)) {
      settings.language = language;
    }
    final theme = _preferences.getString('theme') ?? 'system';
    if (theme == 'system' || theme == 'light' || theme == 'dark') {
      settings.theme = theme;
    }
    settings.dynamicColor =
        _preferences.getBool('dynamic_color') ?? settings.dynamicColor;

    settings.source = _preferences.getString('source') ?? settings.source;
    settings.sourceStagingPath =
        _preferences.getString('source_staging_path') ?? '';
    settings.sourceTreeUri = _preferences.getString('source_tree_uri') ?? '';
    settings.finalDir =
        _preferences.getString('final_dir') ?? settings.finalDir;
    settings.finalTreeUri = _preferences.getString('final_tree_uri') ?? '';
    settings.title = _preferences.getString('title') ?? settings.title;
    settings.customBytes =
        _preferences.getString('custom_bytes') ?? settings.customBytes;
    settings.advanced = _preferences.getBool('advanced') ?? settings.advanced;
    settings.isoPrefix =
        _preferences.getString('iso_prefix') ?? settings.isoPrefix;
    settings.groupTrackLimit =
        _preferences.getString('group_track_limit') ?? settings.groupTrackLimit;
    settings.titleMode =
        _preferences.getString('title_mode') ?? settings.titleMode;
    settings.albumLimit =
        _preferences.getString('album_limit') ?? settings.albumLimit;
    // Older builds used a single switch for both flags.
    settings.keepTemporary =
        _preferences.getBool('keep_tmp') ?? settings.keepTemporary;
    settings.keepIntermediate =
        _preferences.getBool('keep_intermediate') ?? settings.keepTemporary;

    settings.audioMode =
        _preferences.getString('audio_mode') ?? settings.audioMode;
    settings.sampleRate =
        _preferences.getString('sample_rate') ?? settings.sampleRate;
    settings.bits = _preferences.getString('bits') ?? settings.bits;
    settings.dither16 = _preferences.getBool('dither16') ?? settings.dither16;
    settings.externalDir =
        _preferences.getString('external_dir') ?? settings.externalDir;
    settings.externalStagingPath =
        _preferences.getString('external_staging_path') ?? '';
    settings.externalTreeUri =
        _preferences.getString('external_tree_uri') ?? '';

    settings.menu = _preferences.getBool('menu') ?? settings.menu;
    settings.stills = _preferences.getBool('stills') ?? settings.stills;
    settings.tracksPerPage =
        _preferences.getString('tracks_per_page') ?? settings.tracksPerPage;
    settings.coverDim =
        _preferences.getString('cover_dim') ?? settings.coverDim;
    settings.norm = _preferences.getString('norm') ?? settings.norm;
    // Older Android builds stored the system CJK collection as the preferred
    // menu font. That preference must migrate to empty so the shared runtime
    // font (DvdaNotoCJK) is used exactly like Windows' empty default.
    settings.fontSc = AppSettings.migrateLegacyFont(
      _preferences.getString('font_sc') ?? settings.fontSc,
    );
    settings.fontJp = AppSettings.migrateLegacyFont(
      _preferences.getString('font_jp') ?? settings.fontJp,
    );
    settings.fontKr = AppSettings.migrateLegacyFont(
      _preferences.getString('font_kr') ?? settings.fontKr,
    );

    final extras = _preferences.getString('profile_extras');
    if (extras != null && extras.isNotEmpty) {
      try {
        final decoded = jsonDecode(extras);
        if (decoded is Map) {
          settings.profileExtras = <String, Object>{
            for (final entry in decoded.entries)
              if (entry.value != null)
                entry.key.toString(): entry.value as Object,
          };
        }
      } on FormatException {
        // A corrupt cache must not block startup; the next save rewrites it.
      }
    }

    final capacity = _preferences.getInt('capacity');
    if (capacity != null &&
        [
          catalog.dvd5Index,
          catalog.dvd9Index,
          catalog.customIndex,
        ].contains(capacity)) {
      settings.capacity = capacity;
    }
    return settings;
  }

  Future<void> save(AppSettings settings) async {
    final futures = <Future<bool>>[];
    void setString(String key, String value) {
      if (_preferences.getString(key) != value) {
        futures.add(_preferences.setString(key, value));
      }
    }

    void setBool(String key, bool value) {
      if (_preferences.getBool(key) != value) {
        futures.add(_preferences.setBool(key, value));
      }
    }

    void setInt(String key, int value) {
      if (_preferences.getInt(key) != value) {
        futures.add(_preferences.setInt(key, value));
      }
    }

    setString('language', settings.language);
    setString('theme', settings.theme);
    setBool('dynamic_color', settings.dynamicColor);
    setString('source', settings.source);
    setString('source_staging_path', settings.sourceStagingPath);
    setString('source_tree_uri', settings.sourceTreeUri);
    setString('final_dir', settings.finalDir);
    setString('final_tree_uri', settings.finalTreeUri);
    setString('title', settings.title);
    setInt('capacity', settings.capacity);
    setString('custom_bytes', settings.customBytes);
    setBool('advanced', settings.advanced);
    setString('iso_prefix', settings.isoPrefix);
    setString('group_track_limit', settings.groupTrackLimit);
    setString('title_mode', settings.titleMode);
    setString('album_limit', settings.albumLimit);
    setBool('keep_tmp', settings.keepTemporary);
    setBool('keep_intermediate', settings.keepIntermediate);
    setString('audio_mode', settings.audioMode);
    setString('sample_rate', settings.sampleRate);
    setString('bits', settings.bits);
    setBool('dither16', settings.dither16);
    setString('external_dir', settings.externalDir);
    setString('external_staging_path', settings.externalStagingPath);
    setString('external_tree_uri', settings.externalTreeUri);
    setBool('menu', settings.menu);
    setBool('stills', settings.stills);
    setString('tracks_per_page', settings.tracksPerPage);
    setString('cover_dim', settings.coverDim);
    setString('norm', settings.norm);
    setString('font_sc', settings.fontSc);
    setString('font_jp', settings.fontJp);
    setString('font_kr', settings.fontKr);
    setString('profile_extras', jsonEncode(settings.profileExtras));
    if (futures.isEmpty) {
      return;
    }
    await Future.wait(futures);
  }
}
