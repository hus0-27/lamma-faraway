package faraway.lamma;

/** Which files Lamma takes from another app, or from Android's file picker. */
final class Door {
    /**
     * Only an address of Android's own kind ("content://…"): the app that hands it over has to hold the file
     * itself. Never a plain path, which Android would read with Lamma's own rights, and never something that
     * Lamma keeps. `keepersApp` is the app Android says the keeper belongs to, when it says.
     */
    static boolean lets(String kind, String keeper, String keepersApp, String us) {
        if (!"content".equals(kind) || keeper == null) return false;
        String name = bare(keeper);
        return !name.isEmpty() && !name.equals(us) && !name.startsWith(us + ".") && !us.equals(keepersApp);
    }

    /** Android leaves out what stands before an "@" when it looks for the keeper. */
    static String bare(String keeper) {
        return keeper.substring(keeper.lastIndexOf('@') + 1);
    }
}
