// An upgrade of a made-up install: everything of the user's must read the same afterwards.
using Installer;
using Microsoft.Win32;
using System.IO.Compression;
using System.Text;
using Uninstaller;

int failed = 0;
void Check(string what, bool ok) { Console.WriteLine((ok ? "ok   " : "FAIL ") + what); if (!ok) failed++; }

string root = Directory.CreateTempSubdirectory("afterdesk-upgrade-").FullName;
string In(params string[] parts) => Path.Combine([root, .. parts]);
void Write(string path, string text) { Directory.CreateDirectory(Path.GetDirectoryName(path)!); File.WriteAllText(path, text); }

// A 4.x install with what a user adds to it.
string old = In("Documents", "DDLCDesktop");
string[] own =
[
    @"assets\images\monika\mine\1l.png",
    @"assets\images\yuri\sweater\clip.png",
    @"assets\chess\maia-1100.pb.gz",
    @"Chess games\2027-01-01 Monika.pgn",
];
Write(Path.Combine(old, "DDLCDesktop.exe"), "4.x");
foreach (string file in own)
    Write(Path.Combine(old, file), "made up " + file);

// A made-up game: one archive each, with the folders the app needs.
string game = In("game");
Directory.CreateDirectory(game);
Rpa(Path.Combine(game, "images.rpa"), "images/monika/a.txt");
Rpa(Path.Combine(game, "audio.rpa"), "bgm/a.txt", "sfx/a.txt");
Rpa(Path.Combine(game, "fonts.rpa"), "gui/a.txt");

Installation Make(string folder, string earlier, string? kept = null) => new()
{
    GameFolder = game,
    Folder = folder,
    EarlierInstalls = [earlier],
    OldAppRunning = () => false,
    Kept = kept,
    Payload = () =>
    {
        MemoryStream zip = new();
        using (ZipArchive z = new(zip, ZipArchiveMode.Create, true))
            foreach (string name in (string[])["AfterDesk.exe", "Uninstaller.exe"])
                using (StreamWriter w = new(z.CreateEntry(name).Open())) w.Write("5.0");
        zip.Position = 0;
        return zip;
    },
    // Offline: the old chess networks are then the only ones.
    ChessNetworks = (_, _) => Task.FromResult(false),
    FanOutfits = (_, _) => Task.FromResult(false),
};
bool Same(string folder) => own.All(f => File.Exists(Path.Combine(folder, f)) && File.ReadAllText(Path.Combine(folder, f)) == "made up " + f);

string first = In("Programs", "AfterDesk");
await Make(first, old).Run(_ => { }, default);
Check("4.x to 5: outfits, chess networks and games are brought along", Same(first));
Check("...and the old folder is as it was", Same(old));

Write(Path.Combine(first, @"assets\images\monika\mine\1l.png"), "changed since");
await Make(first, old).Run(_ => { }, default);
Check("installing over it again keeps the newer file", File.ReadAllText(Path.Combine(first, @"assets\images\monika\mine\1l.png")) == "changed since");
Write(Path.Combine(first, @"assets\images\monika\mine\1l.png"), "made up " + own[0]);

string kept = In("AppData", "AfterDesk-kept");
UninstallHelper.KeepFiles(first, kept);
Directory.Delete(first, true);
string again = In("Elsewhere", "AfterDesk");
await Make(again, kept, kept).Run(_ => { }, default);
Check("uninstall, then install: outfits and games come back",
    own.Where(f => !f.Contains("chess\\")).All(f => File.Exists(Path.Combine(again, f)) && File.ReadAllText(Path.Combine(again, f)) == "made up " + f));
Check("...and the kept copy is removed", !Directory.Exists(kept));

// 3.1.0 installed somewhere else, known only by its desktop shortcut.
string custom = In("Games", "DDLCDesktop"), shortcuts = In("Shortcuts");
Write(Path.Combine(custom, "DDLCDesktop.exe"), "3.1");
foreach (string file in own.Where(f => f.Contains("images")))
    Write(Path.Combine(custom, file), "made up " + file);
Directory.CreateDirectory(shortcuts);
dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
dynamic link = shell.CreateShortcut(Path.Combine(shortcuts, "DDLC Desktop.lnk"));
link.TargetPath = Path.Combine(custom, "DDLCDesktop.exe");
link.Save();
Check("3.1 in another folder is found by its shortcut", EarlierInstall.Find(shortcuts).Contains(custom, StringComparer.OrdinalIgnoreCase));
string moved = In("From31", "AfterDesk");
await Make(moved, custom).Run(_ => { }, default);
Check("...and its added outfits are brought along",
    own.Where(f => f.Contains("images")).All(f => File.Exists(Path.Combine(moved, f))));
Check("an old app that is still running stops the install",
    Installation.Problem(In("Fresh"), long.MaxValue, () => true)?.StartsWith("DDLC Desktop is running") == true);

const string testKey = @"Software\AfterDeskUpgradeTest";
using (RegistryKey key = Registry.CurrentUser.CreateSubKey(testKey))
{
    key.SetValue("DDLCDesktop", "\"C:\\old\\DDLCDesktop.exe\"");
    EarlierInstall.MoveAutostart(again, testKey);
    Check("start with Windows moves to the new app",
        key.GetValue("DDLCDesktop") == null && key.GetValue("AfterDesk") as string == $"\"{Path.Combine(again, "AfterDesk.exe")}\"");
    key.DeleteValue("AfterDesk");
    EarlierInstall.MoveAutostart(again, testKey);
    Check("...and stays off if it was off", key.GetValue("AfterDesk") == null);
}
Registry.CurrentUser.DeleteSubKey(testKey);

Directory.Delete(root, true);
return failed;

// A Ren'Py 3.0 archive holding the named files.
static void Rpa(string path, params string[] names)
{
    const int key = 0x1234, header = 34;
    MemoryStream data = new(), index = new();
    BinaryWriter pickle = new(index);
    pickle.Write([0x80, 2, (byte)'}', (byte)'(']);
    foreach (string name in names)
    {
        byte[] body = Encoding.UTF8.GetBytes(name), text = Encoding.UTF8.GetBytes(name);
        pickle.Write((byte)'X'); pickle.Write(text.Length); pickle.Write(text);
        pickle.Write((byte)']');
        pickle.Write((byte)'J'); pickle.Write((int)(header + data.Length) ^ key);
        pickle.Write((byte)'J'); pickle.Write(body.Length ^ key);
        pickle.Write([0x86, (byte)'a']);
        data.Write(body);
    }
    pickle.Write([(byte)'u', (byte)'.']);
    using FileStream file = File.Create(path);
    file.Write(Encoding.ASCII.GetBytes($"RPA-3.0 {header + data.Length:x16} {key:x8}\n"));
    data.WriteTo(file);
    using ZLibStream packed = new(file, CompressionLevel.Optimal);
    index.WriteTo(packed);
}
