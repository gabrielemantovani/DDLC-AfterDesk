using System.IO.Compression;
using System.Security.Cryptography;

namespace Installer
{
    /// <summary>
    /// The Maia chess networks (GPL-3.0), fetched from their authors at install time, so that
    /// releases don't carry them. The game works without them.
    /// </summary>
    public static class MaiaNetworks
    {
        private const string Source = "https://raw.githubusercontent.com/CSSLab/maia-chess/749204cf5979ce7f8b0412e804a4ee7c83c49ff8/";

        /// <summary>File name, path in the repository, SHA-256 of the file as installed.</summary>
        private static readonly (string Name, string Path, string Sha256)[] Files =
        [
            ("maia-1100.pb", "maia_weights/maia-1100.pb.gz", "1a36a309ccd5a65bf8aea0018c33eb74c3e0f7ccf2fa668232a1ae4b173b20c5"),
            ("maia-1300.pb", "maia_weights/maia-1300.pb.gz", "8a086f0481ce5b7deea73e757865859cbc08999c79b25545f218069ae3cee737"),
            ("maia-1500.pb", "maia_weights/maia-1500.pb.gz", "179b81ab2d19a555f3fc85c72669d21f9712964d507bd500408a52a77f077778"),
            ("maia-1900.pb", "maia_weights/maia-1900.pb.gz", "e8fe5a7f35594d4190c440a2716fda57ba9d071b26175d509476be7a4fda052a"),
            ("LICENSE", "LICENSE", "3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986"),
        ];

        /// <summary>
        /// Downloads the files into <paramref name="folder"/>. Returns false if any could not be
        /// fetched or did not match its checksum; such a file is not written.
        /// </summary>
        public static async Task<bool> Download(string folder, string source = Source, CancellationToken token = default)
        {
            try
            {
                Directory.CreateDirectory(folder);
                using HttpClient http = new() { Timeout = TimeSpan.FromSeconds(30) };
                foreach (var (name, path, sha256) in Files)
                {
                    byte[] bytes = await http.GetByteArrayAsync(source + path, token).ConfigureAwait(false);
                    if (path.EndsWith(".gz"))
                    {
                        using GZipStream gzip = new(new MemoryStream(bytes), CompressionMode.Decompress);
                        using MemoryStream unpacked = new();
                        gzip.CopyTo(unpacked);
                        bytes = unpacked.ToArray();
                    }
                    if (!Convert.ToHexString(SHA256.HashData(bytes)).Equals(sha256, StringComparison.OrdinalIgnoreCase))
                    {
                        return false;
                    }
                    File.WriteAllBytes(Path.Combine(folder, name), bytes);
                }
                return true;
            }
            // Offline, blocked or a full disk: the install goes on without them.
            catch (Exception)
            {
                return false;
            }
        }
    }
}
