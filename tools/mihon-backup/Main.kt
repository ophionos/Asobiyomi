// Mihon's own backup classes as a judge (run.sh). `make FILE` writes an invented backup, `show FILE` says what Mihon finds in one.
import eu.kanade.tachiyomi.data.backup.BackupReader
import eu.kanade.tachiyomi.data.backup.BackupWriter
import eu.kanade.tachiyomi.data.backup.models.*
import eu.kanade.tachiyomi.source.model.UpdateStrategy
import kotlinx.serialization.json.Json
import kotlinx.serialization.protobuf.ProtoBuf
import okio.buffer
import okio.gzip
import okio.sink
import okio.source
import java.io.File

fun main(args: Array<String>) {
    val file = File(args[1])
    if (args[0] == "make") make(file) else show(file)
}

private fun show(file: File) {
    val json = Json { prettyPrint = true; encodeDefaults = true }
    file.source().gzip().buffer().use {
        val reader = BackupReader(it, ProtoBuf)
        while (reader.nextEntry()) {
            val entry = reader.readEntry()
            // Ours says these, where Mihon's may leave them out. Filled in as Mihon does when it restores.
            entry.viewer_flags = entry.viewer_flags ?: entry.viewer
            entry.dateAdded = entry.getMangaImpl().favoriteAt?.toEpochMilliseconds() ?: entry.dateAdded
            println(json.encodeToString(BackupManga.serializer(), entry))
            // What the restore makes of it: this also reads the memos, and fails on a broken one.
            println(entry.getMangaImpl())
            entry.chapters.forEach { chapter -> println(chapter.toChapterImpl()) }
            entry.history.forEach { history -> println(history.getHistoryImpl()) }
            entry.tracking.forEach { track -> println(track.getTrackImpl()) }
        }
        val others = reader.readMetadata()
        others.backupExtensionStores.forEach { store ->
            store.badgeLabel = store.badgeLabel ?: store.name
            store.isLegacy = store.isLegacy ?: true
        }
        println(json.encodeToString(Backup.serializer(), others))
    }
}

private fun make(file: File) {
    file.sink().gzip().buffer().use {
        val writer = BackupWriter(it, ProtoBuf)
        entries.forEach(writer::writeEntry)
        writer.writeMetadata(others)
    }
}

private val entries = listOf(
    BackupManga(
        source = -6_000_000_000_000_000_001,
        url = "/manga/one?x=1#ü",
        title = "Invented: 遊び読み",
        artist = "An Artist",
        author = "An Author",
        description = "Line one\nLine two",
        genre = listOf("Action", "Slice of Life"),
        status = 1,
        thumbnailUrl = "https://example.invalid/cover.jpg",
        dateAdded = 1_700_000_000_123,
        viewer = 2,
        chapters = listOf(
            BackupChapter(
                url = "/c/10.1", name = "Chapter 10.1", scanlator = "Group A, Group B", read = true, lastPageRead = 0,
                dateFetch = 1_700_000_001_000, dateUpload = 1_690_000_000_000, chapterNumber = 10.1f, sourceOrder = 0,
                memo = """{"id":"abc","n":[1,2]}""".encodeToByteArray(),
            ),
            BackupChapter(url = "/c/10", name = "Chapter 10", bookmark = true, lastPageRead = 7, chapterNumber = 10f, sourceOrder = 1),
            BackupChapter(url = "/c/extra", name = "", chapterNumber = -1f, sourceOrder = 2),
            BackupChapter(url = "/c/0", name = "Prologue", sourceOrder = 3),
        ),
        categories = listOf(0, 2),
        tracking = listOf(
            // MyAnimeList's own number for "planned".
            BackupTracking(syncId = 1, libraryId = 0, mediaId = 5, trackingUrl = "https://myanimelist.net/manga/5", totalChapters = 12, score = 8f,
                status = 6, startedReadingDate = 1_700_000_000_000, private = true),
            BackupTracking(syncId = 2, libraryId = 3, title = "Tracked", lastChapterRead = 10.1f, score = 85f, status = 1, mediaId = 77),
            // One that we don't know.
            BackupTracking(syncId = 3, libraryId = 9, title = "Elsewhere", status = 2, mediaId = 6),
        ),
        chapterFlags = 0x00100102,
        viewer_flags = 0x2A,
        history = listOf(BackupHistory("/c/10.1", 1_700_000_100_000, 61_000), BackupHistory("/c/10", 1_700_000_200_000)),
        favoriteModifiedAt = 1_700_000_300,
        excludedScanlators = listOf("Group C"),
        notes = "A note",
        initialized = true,
        memo = """{"key":"value"}""".encodeToByteArray(),
        nextUpdate = 1_800_000_000_000,
    ),
    // Only read, not in the library.
    BackupManga(source = 2, url = "/manga/two", title = "Second", favorite = false, updateStrategy = UpdateStrategy.ONLY_FETCH_ONCE),
    // From before "added" and the newer flags were kept.
    BackupManga(source = 2, url = "/manga/three", title = "Third", viewer = 3, favoriteModifiedAt = 1_600_000_000),
    // As little as possible.
    BackupManga(source = 0, url = ""),
)

private val settings = listOf(
    BackupPreference("int", IntPreferenceValue(-3)),
    BackupPreference("long", LongPreferenceValue(5_000_000_000)),
    BackupPreference("float", FloatPreferenceValue(1.5f)),
    BackupPreference("text", StringPreferenceValue("")),
    BackupPreference("switch", BooleanPreferenceValue(false)),
    BackupPreference("texts", StringSetPreferenceValue(setOf("en", "de"))),
    BackupPreference("none", StringSetPreferenceValue(emptySet())),
)

private val others = Backup(
    backupManga = emptyList(),
    backupCategories = listOf(BackupCategory("Reading", 0, 4, 0), BackupCategory("Later", 2, 9, 68)),
    backupSources = listOf(BackupSource("Invented Source", -6_000_000_000_000_000_001), BackupSource("", 2)),
    backupPreferences = settings,
    backupSourcePreferences = listOf(BackupSourcePreferences("source_2", settings)),
    backupExtensionStores = listOf(
        BackupExtensionStore("https://example.invalid/index.pb", "Invented Store", "Inv", "ab".repeat(32), "", null, false, null),
        BackupExtensionStore("https://example.invalid/repo.json", "Old Store", null, "cd".repeat(32), "https://example.invalid", "x", null, "y"),
    ),
)
