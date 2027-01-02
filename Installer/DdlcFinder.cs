using System.IO.Compression;

namespace Installer
{
    /// <summary>Finds the user's own copy of the game: Steam, or a download.</summary>
    internal static class DdlcFinder
    {
        public const string DownloadPage = "https://ddlc.moe/";

        /// <summary>Where the archives from a downloaded zip are put.</summary>
        public static readonly string ZipFolder = Path.Combine(Path.GetTempPath(), "AfterDesk-ddlc");

        public static bool IsGame(string folder) =>
            !string.IsNullOrEmpty(folder) && GameAssets.RequiredRpas.All(rpa => File.Exists(Path.Combine(folder, "game", rpa)));

        public static string? Find() => Steam() ?? InDownloads();

        private static string? Steam()
        {
            foreach (string key in new[] { @"SOFTWARE\WOW6432Node\Valve\Steam", @"SOFTWARE\Valve\Steam" })
            {
                using var reg = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(key);
                if (reg?.GetValue("InstallPath") is not string steam)
                    continue;
                List<string> libraries = [steam];
                string vdf = Path.Combine(steam, "steamapps", "libraryfolders.vdf");
                if (File.Exists(vdf))
                {
                    // VDF lines of interest: "path"   "C:\\SteamLibrary"
                    libraries.AddRange(File.ReadLines(vdf)
                        .Select(line => line.Split('"'))
                        .Where(parts => parts.Length >= 4 && parts[1] == "path")
                        .Select(parts => parts[3].Replace("\\\\", "\\")));
                }
                string? found = libraries
                    .Select(library => Path.Combine(library, "steamapps", "common", "Doki Doki Literature Club"))
                    .FirstOrDefault(IsGame);
                if (found != null)
                    return found;
            }
            return null;
        }

        /// <summary>An unpacked game or the downloaded zip, in the Downloads folder.</summary>
        private static string? InDownloads()
        {
            string downloads = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Downloads");
            try
            {
                if (!Directory.Exists(downloads))
                    return null;
                foreach (string folder in Directory.GetDirectories(downloads, "*ddlc*")
                    .Concat(Directory.GetDirectories(downloads, "*Doki*")))
                {
                    string? game = Directory.GetDirectories(folder).Prepend(folder).FirstOrDefault(IsGame);
                    if (game != null)
                        return game;
                }
                return Directory.GetFiles(downloads, "ddlc*.zip")
                    .OrderByDescending(File.GetLastWriteTimeUtc)
                    .Select(FromZip)
                    .FirstOrDefault(found => found != null);
            }
            catch (Exception e) when (e is IOException or UnauthorizedAccessException)
            {
                return null;
            }
        }

        /// <summary>
        /// Takes the game's archives out of a downloaded zip into a temporary folder. Null if it
        /// holds none, or the download isn't finished.
        /// </summary>
        public static string? FromZip(string zip)
        {
            string folder = ZipFolder;
            try
            {
                using ZipArchive archive = ZipFile.OpenRead(zip);
                var wanted = GameAssets.RequiredRpas
                    .Select(rpa => archive.Entries.FirstOrDefault(e => ("/" + e.FullName).EndsWith("/game/" + rpa, StringComparison.OrdinalIgnoreCase)))
                    .ToList();
                if (wanted.Any(entry => entry == null))
                    return null;
                Directory.CreateDirectory(Path.Combine(folder, "game"));
                foreach (ZipArchiveEntry? entry in wanted)
                    entry!.ExtractToFile(Path.Combine(folder, "game", entry!.Name), overwrite: true);
                return folder;
            }
            catch (Exception e) when (e is IOException or InvalidDataException or UnauthorizedAccessException)
            {
                return null;
            }
        }
    }
}
