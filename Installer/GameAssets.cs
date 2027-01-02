namespace Installer
{
    /// <summary>The files of the user's own game, and of the user's own in an earlier install.</summary>
    internal static class GameAssets
    {
        /// <summary>The archives the game assets are extracted from.</summary>
        public static readonly string[] RequiredRpas = ["images.rpa", "audio.rpa", "fonts.rpa"];

        public static readonly string[] Folders = ["images", "gui", "sfx", "bgm"];
        private static readonly string[] Characters = ["monika", "yuri", "natsuki", "sayori"];

        /// <summary>
        /// Unpacks what the app uses of the game's archives into <paramref name="assets"/>. The
        /// game folder is only read.
        /// </summary>
        public static void Extract(string gameFolder, string assets, IEnumerable<string> archives, Action step)
        {
            foreach (string archive in archives)
            {
                RpaArchive.Extract(Path.Combine(gameFolder, archive), assets, Folders);
                step();
            }
            if (Folders.Any(name => !Directory.Exists(Path.Combine(assets, name))))
                throw new Exception("This copy of DDLC lacks files the app needs. Download it again from ddlc.moe and rerun the installer.");
        }

        /// <summary>Moves added outfits from <paramref name="assets"/> into <paramref name="kept"/>.</summary>
        public static void KeepOutfits(string assets, string kept) => MoveOutfits(Path.Combine(assets, "images"), kept);

        /// <summary>
        /// Puts them back. One that can't go back (a folder of that name is there) stays in
        /// <paramref name="kept"/>.
        /// </summary>
        public static void RestoreOutfits(string assets, string kept)
        {
            MoveOutfits(kept, Path.Combine(assets, "images"));
            foreach (string name in Characters)
                DeleteIfEmpty(Path.Combine(kept, name));
            DeleteIfEmpty(kept);
        }

        private static void MoveOutfits(string from, string to)
        {
            foreach (string character in Characters)
            {
                string source = Path.Combine(from, character);
                if (!Directory.Exists(source))
                    continue;
                foreach (string outfit in Directory.GetDirectories(source))
                {
                    string destination = Path.Combine(to, character, Path.GetFileName(outfit));
                    if (Directory.Exists(destination))
                        continue;
                    Directory.CreateDirectory(Path.Combine(to, character));
                    Directory.Move(outfit, destination);
                }
            }
        }

        private static void DeleteIfEmpty(string folder)
        {
            if (Directory.Exists(folder) && !Directory.EnumerateFileSystemEntries(folder).Any())
                Directory.Delete(folder);
        }
    }
}
