import java.text.Normalizer;
import java.util.regex.Pattern;

/** Patterns that name a block of Unicode. */
public class Patterns {
    /** How extensions take the accents off a name. */
    public static String withoutAccents() {
        String apart = Normalizer.normalize("\u00c9t\u00e9 \u00e0 No\u00ebl", Normalizer.Form.NFD);
        return Pattern.compile("\\p{InCombiningDiacriticalMarks}+").matcher(apart).replaceAll("");
    }

    /** The patterns that gave another answer than Java's, one on each line. */
    public static String wrong() {
        String wrong = "";
        wrong += check("\\p{InCombiningDiacriticalMarks}+", "\u0301\u0308", true);
        wrong += check("\\p{InCombiningDiacriticalMarks}+", "e", false);
        wrong += check("\\P{InCombiningDiacriticalMarks}+", "e", true);
        wrong += check("\\P{InCombiningDiacriticalMarks}+", "\u0301\u0308", false);
        // Inside a class, and with the other ways to write a name.
        wrong += check("[a-z\\p{InCombiningDiacriticalMarks}]+", "e\u0301", true);
        wrong += check("[^\\p{InCombining Diacritical Marks}]+", "e\u0301", false);
        wrong += check("\\p{InHiragana}\\p{InCJK_Unified_Ideographs}", "\u3042\u6f22", true);
        // No text holds half of a pair.
        wrong += check("\\p{InHighSurrogates}", "\ud83d\ude00", false);
        // What is no block stays as it was.
        wrong += check("\\p{IsHiragana}\\p{Lu}", "\u3042A", true);
        wrong += check("\\Q\\p{InHiragana}\\E", "\\p{InHiragana}", true);
        return wrong;
    }

    private static String check(String pattern, String text, boolean fits) {
        return Pattern.matches(pattern, text) == fits ? "" : pattern + "\n";
    }

    /** The same on a PC's Java, to see that the answers above are right. */
    public static void main(String[] args) {
        System.out.println(withoutAccents() + "\n" + wrong());
    }
}
