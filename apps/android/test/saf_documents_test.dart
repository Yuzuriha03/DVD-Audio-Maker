import 'dart:async';

import 'package:dvda_maker/src/services/saf_documents.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:saf/saf.dart';

class _PendingSaf extends Saf {
  final entries = StreamController<SafWalkEntry>();
  final opening = Completer<void>();
  final secondFile = Completer<SafOpenFd>();
  final closed = <int>[];

  @override
  Stream<SafWalkEntry> walk(String dirUri) => entries.stream;

  @override
  Future<SafOpenFd> openFileDescriptor(String uri, String mode) async {
    if (uri.endsWith('1.flac')) {
      return const SafOpenFd(fd: 1, path: '/proc/self/fd/1');
    }
    opening.complete();
    return secondFile.future;
  }

  @override
  Future<void> closeFileDescriptor(int fd) async {
    closed.add(fd);
  }
}

void main() {
  test('cancellation ends a scan while waiting for the next entry', () async {
    final saf = _PendingSaf();
    addTearDown(saf.entries.close);
    final adapter = SafDocumentAdapter(saf: saf);
    final scan = adapter.openTree('/music', 'content://tree');
    final stopped = expectLater(scan, throwsStateError);
    await adapter.cancel();
    await stopped;
    expect(saf.entries.hasListener, isFalse);
  });

  test('cancellation releases existing descriptors and late results', () async {
    final saf = _PendingSaf();
    addTearDown(saf.entries.close);
    final adapter = SafDocumentAdapter(saf: saf);
    final scan = adapter.openTree('/music', 'content://tree');
    for (final name in ['1.flac', '2.flac']) {
      saf.entries.add(
        SafWalkEntry(
          relativePath: name,
          file: SafDocumentFile(
            uri: 'content://tree/$name',
            name: name,
            isDir: false,
            length: 10,
            lastModified: 0,
          ),
        ),
      );
    }
    await saf.opening.future;
    final stopped = expectLater(scan, throwsStateError);
    await adapter.cancel();
    await stopped;
    expect(saf.closed, [1]);
    saf.secondFile.complete(const SafOpenFd(fd: 2, path: '/proc/self/fd/2'));
    await Future<void>.delayed(Duration.zero);
    expect(saf.closed, [1, 2]);
    expect(saf.entries.hasListener, isFalse);
  });

  test('descriptor collections preserve logical and native paths', () {
    const document = SafNativeDocument(
      uri: 'content://source/01.flac',
      relativePath: 'Album/01.flac',
      logicalPath: '/storage/Music/Album/01.flac',
      nativePath: '/proc/self/fd/42',
      size: 1,
      lastModified: null,
    );
    expect(document.nativePath, '/proc/self/fd/42');
    expect(document.logicalPath, '/storage/Music/Album/01.flac');
  });

  test(
    'normalizeSafRelativePath cleans valid segments and blocks traversal',
    () {
      expect(
        normalizeSafRelativePath(r'\Disc 1\./Track:01?.flac'),
        'Disc 1/Track_01_.flac',
      );
      expect(
        joinSafLogicalPath('/storage/Music/', r'Album\01.flac'),
        '/storage/Music/Album/01.flac',
      );
      for (final invalid in ['', '/', './', '../secret.flac', r'a\..\b.flac']) {
        expect(
          () => normalizeSafRelativePath(invalid),
          throwsFormatException,
          reason: 'expected traversal/empty rejection for $invalid',
        );
      }
    },
  );

  test('isRelevantSafSourceDocument keeps only tracks and cover images', () {
    expect(isRelevantSafSourceDocument('Album/01 Track.FLAC'), isTrue);
    expect(isRelevantSafSourceDocument('Album/02.m4a'), isTrue);
    expect(isRelevantSafSourceDocument('Album/Cover.JPG'), isTrue);
    expect(isRelevantSafSourceDocument('cover.webp'), isTrue);
    expect(isRelevantSafSourceDocument('Album/notes.txt'), isFalse);
    expect(isRelevantSafSourceDocument('Album/album.cue'), isFalse);
    expect(isRelevantSafSourceDocument('.DS_Store'), isFalse);
  });
}
