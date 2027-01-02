using System.Diagnostics;

namespace Installer
{
    /// <summary>The files of the user's own game, and of the user's own in an earlier install.</summary>
    internal static class GameAssets
    {
        private static readonly string[] Folders = ["images", "gui", "sfx", "bgm"];
        private static readonly string[] Characters = ["monika", "yuri", "natsuki", "sayori"];

        /// <summary>
        /// Unpacks the game's archives into <paramref name="assets"/>. It works on copies in a
        /// folder of its own, so nothing in the game folder (a mod's files, say) is touched.
        /// </summary>
        public static void Extract(string rpaExtract, string gameFolder, string assets, IEnumerable<string> archives, Action step)
        {
            string work = assets.TrimEnd(Path.DirectorySeparatorChar) + ".unpacking";
            if (Directory.Exists(work))
                Directory.Delete(work, true);
            Directory.CreateDirectory(work);
            try
            {
                foreach (string archive in archives)
                {
                    string copy = Path.Combine(work, archive);
                    File.Copy(Path.Combine(gameFolder, archive), copy);
                    Run(rpaExtract, copy);
                    File.Delete(copy);
                    step();
                }
                Directory.CreateDirectory(assets);
                foreach (string name in Folders)
                {
                    string source = Path.Combine(work, name);
                    if (!Directory.Exists(source))
                        throw new Exception("RPA extraction did not produce expected folders.");
                    FolderMove.Move(source, Path.Combine(assets, name));
                }
            }
            finally
            {
                if (Directory.Exists(work))
                    Directory.Delete(work, true);
            }
        }

        private static void Run(string rpaExtract, string archive)
        {
            ProcessStartInfo startInfo = new()
            {
                FileName = rpaExtract,
                Arguments = $"\"{archive}\"",
                CreateNoWindow = true,
                UseShellExecute = false,
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                RedirectStandardInput = true,
            };
            using Process process = Process.Start(startInfo)!;
            process.StandardInput.WriteLine();
            // Both pipes are emptied while it runs: a full one would stall it for good.
            process.OutputDataReceived += (_, _) => { };
            process.BeginOutputReadLine();
            string errorOutput = process.StandardError.ReadToEnd();
            process.WaitForExit();
            if (process.ExitCode != 0)
                throw new Exception("RPA extraction failed: " + errorOutput);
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
