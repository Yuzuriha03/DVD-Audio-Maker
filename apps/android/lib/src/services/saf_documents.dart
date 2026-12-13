import 'dart:async';

import 'package:saf/saf.dart';

class SafNativeDocument {
  const SafNativeDocument({
    required this.uri,
    required this.relativePath,
    required this.logicalPath,
    required this.nativePath,
    required this.size,
    required this.lastModified,
  });

  final String uri;
  final String relativePath;
  final String logicalPath;
  final String nativePath;
  final int size;
  final DateTime? lastModified;
}

class SafDocumentCollection {
  const SafDocumentCollection(this.documents, this._descriptors, this._close);

  final List<SafNativeDocument> documents;
  final List<SafOpenFd> _descriptors;
  final Future<void> Function(int fd) _close;

  Map<String, String> toProfileMap() => {
    for (final document in documents) document.logicalPath: document.nativePath,
  };

  Future<void> close() async {
    for (final descriptor in _descriptors) {
      await _close(descriptor.fd);
    }
  }
}

final RegExp _safInvalidChars = RegExp(r'[<>:"|?*\x00-\x1f\x7f]');

/// Normalizes a provider-reported SAF relative path and rejects traversal (`..`).
String normalizeSafRelativePath(String raw) {
  final parts = raw.replaceAll('\\', '/').split('/');
  final clean = <String>[];
  for (final part in parts) {
    final trimmed = part.trim();
    if (trimmed.isEmpty || trimmed == '.') {
      continue;
    }
    if (trimmed == '..') {
      throw FormatException('Invalid SAF relative path segment: $raw');
    }
    final sanitized = trimmed
        .replaceAll(_safInvalidChars, '_')
        .replaceAll(RegExp(r'[. ]+$'), '');
    if (sanitized.isEmpty || sanitized == '.' || sanitized == '..') {
      throw FormatException('Invalid SAF relative path segment: $raw');
    }
    clean.add(sanitized);
  }
  if (clean.isEmpty) {
    throw FormatException('Empty SAF relative path: $raw');
  }
  return clean.join('/');
}

/// Joins a SAF root prefix and normalized relative path with a single separator.
String joinSafLogicalPath(String root, String relativePath) {
  final normalizedRelative = normalizeSafRelativePath(relativePath);
  final trimmedRoot = root.replaceFirst(RegExp(r'/+$'), '');
  if (trimmedRoot.isEmpty) {
    return '/$normalizedRelative';
  }
  return '$trimmedRoot/$normalizedRelative';
}

/// Returns true when [relativePath] can participate in authoring or menus.
bool isRelevantSafSourceDocument(String relativePath) {
  final lastSlash = relativePath.lastIndexOf('/');
  final base =
      (lastSlash >= 0 ? relativePath.substring(lastSlash + 1) : relativePath)
          .toLowerCase();
  return base.endsWith('.flac') ||
      base.endsWith('.m4a') ||
      base == 'cover.jpg' ||
      base == 'cover.jpeg' ||
      base == 'cover.png' ||
      base == 'cover.webp';
}

class SafDocumentAdapter {
  SafDocumentAdapter({Saf? saf}) : _saf = saf ?? Saf();

  final Saf _saf;
  StreamIterator<SafWalkEntry>? _walk;
  Completer<SafOpenFd?>? _pendingOpen;

  Future<void> cancel() async {
    final walk = _walk;
    _walk = null;
    _pendingOpen?.complete(null);
    _pendingOpen = null;
    await walk?.cancel();
  }

  // SAF has no cancellation handle for an individual descriptor request.
  // Release a late result even if the user has already started another task.
  Future<SafOpenFd?> _openDescriptor(String uri) async {
    final pending = Completer<SafOpenFd?>();
    _pendingOpen = pending;
    final opening = _saf.openFileDescriptor(uri, 'r');
    try {
      final descriptor = await Future.any([opening, pending.future]);
      if (descriptor == null) {
        unawaited(
          opening
              .then((lateFd) => _saf.closeFileDescriptor(lateFd.fd))
              .catchError((Object _) {}),
        );
      }
      return descriptor;
    } finally {
      if (_pendingOpen == pending) _pendingOpen = null;
    }
  }

  Future<SafDocumentCollection> openTree(String root, String treeUri) async {
    final opened = <SafOpenFd>[];
    final documents = <SafNativeDocument>[];
    final walk = StreamIterator(_saf.walk(treeUri));
    _walk = walk;
    try {
      while (await walk.moveNext()) {
        if (_walk != walk) break;
        final entry = walk.current;
        if (entry.file.isDir) {
          continue;
        }
        final relative = normalizeSafRelativePath(entry.relativePath);
        if (!isRelevantSafSourceDocument(relative)) {
          continue;
        }
        if (opened.length >= 512) {
          throw StateError('Too many SAF documents for descriptor mapping');
        }
        final logical = joinSafLogicalPath(root, relative);
        final descriptor = await _openDescriptor(entry.file.uri);
        if (descriptor == null) break;
        opened.add(descriptor);
        documents.add(
          SafNativeDocument(
            uri: entry.file.uri,
            relativePath: relative,
            logicalPath: logical,
            nativePath: descriptor.path,
            size: entry.file.length,
            lastModified: DateTime.fromMillisecondsSinceEpoch(
              entry.file.lastModified,
            ),
          ),
        );
      }
      if (_walk != walk) {
        throw StateError('SAF document scan cancelled');
      }
      documents.sort((a, b) => a.logicalPath.compareTo(b.logicalPath));
      return SafDocumentCollection(documents, opened, _saf.closeFileDescriptor);
    } catch (_) {
      for (final descriptor in opened) {
        await _saf.closeFileDescriptor(descriptor.fd);
      }
      rethrow;
    } finally {
      if (_walk == walk) _walk = null;
      await walk.cancel();
    }
  }
}
