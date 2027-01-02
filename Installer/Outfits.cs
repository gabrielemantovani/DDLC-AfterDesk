using System.IO.Compression;

namespace Installer
{
    /// <summary>
    /// The fan outfits, fetched at install time from their own release, so that one can be
    /// taken down without a new installer. The app works without them.
    /// </summary>
    internal static class Outfits
    {
        private const string Source = "https://github.com/gabrielemantovani/DDLC-AfterDesk/releases/download/outfits/AfterDesk-outfits.zip";

        /// <summary>
        /// Unpacks them into <paramref name="images"/>, leaving any file already there as it is.
        /// False if they could not be fetched.
        /// </summary>
        public static async Task<bool> Download(string images, string source = Source, CancellationToken token = default)
        {
            try
            {
                using HttpClient http = new() { Timeout = TimeSpan.FromMinutes(5) };
                using ZipArchive zip = new(new MemoryStream(await http.GetByteArrayAsync(source, token).ConfigureAwait(false)));
                Unpack(zip, images);
                return true;
            }
            // Offline, blocked or a full disk: the install goes on without them.
            catch (Exception)
            {
                return false;
            }
        }

        public static void Unpack(ZipArchive zip, string images)
        {
            string root = Path.GetFullPath(images) + Path.DirectorySeparatorChar;
            foreach (ZipArchiveEntry entry in zip.Entries.Where(e => e.Name.Length > 0))
            {
                string target = Path.GetFullPath(Path.Combine(root, entry.FullName));
                if (!target.StartsWith(root, StringComparison.OrdinalIgnoreCase) || File.Exists(target))
                    continue;
                Directory.CreateDirectory(Path.GetDirectoryName(target)!);
                entry.ExtractToFile(target);
            }
        }
    }
}
