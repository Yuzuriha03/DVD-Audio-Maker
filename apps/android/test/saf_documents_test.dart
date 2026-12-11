import 'package:dvda_maker/src/services/saf_documents.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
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
