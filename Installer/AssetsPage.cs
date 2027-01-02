using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Data;
using System.Drawing;
using System.Text;
using System.Windows.Forms;
using System.IO;

namespace Installer
{
    public partial class AssetsPage : UserControl, IWizardPage
    {
        private readonly MainForm mf;
        private readonly InstallerContext ctx;

        public string Title => "Set up";
        public string Description => "AfterDesk uses the art and music of your own copy of DDLC.";
        public ButtonLayout ButtonLayout => ButtonLayout.CancelNext;

        public bool CanButtonRight() => false;
        public bool CanButtonLeft() => true;

        /// <summary>The archives the game assets are extracted from.</summary>
        internal static readonly string[] RequiredRpas = ["images.rpa", "audio.rpa", "fonts.rpa"];

        // Looks again while the user downloads the game.
        private readonly System.Windows.Forms.Timer watch = new() { Interval = 3000 };

        public AssetsPage(MainForm mf, InstallerContext ctx)
        {
            this.mf = mf;
            this.ctx = ctx;
            InitializeComponent();
            button1.Text = "Browse";
            LinkLabel download = new() { Text = "Don't have it? Download DDLC free from ddlc.moe", AutoSize = true, Location = new Point(13, 168) };
            download.LinkClicked += (_, _) =>
            {
                try { Elevation.OpenUrlUnelevated(DdlcFinder.DownloadPage); }
                catch (Exception) { MessageBox.Show("Open " + DdlcFinder.DownloadPage + " in your browser.", "Download DDLC"); }
            };
            panel1.Controls.Add(download);
            watch.Tick += (_, _) => Look();
        }

        public void OnEnterPage()
        {
            if (DdlcFinder.IsGame(ctx.ddlcFolder))
                Use(ctx.ddlcFolder);
            else
                Look();
        }

        public void OnLeavePage() => watch.Stop();

        private void Look()
        {
            string? found = DdlcFinder.Find();
            if (found != null)
            {
                Use(found);
                return;
            }
            status.Text = "Looking for DDLC. Download the zip to your Downloads folder and it is picked up on its own.";
            mf.SetButtonsEnabled(true, false);
            watch.Start();
        }

        private void Use(string folder)
        {
            watch.Stop();
            ctx.ddlcFolder = folder;
            textBox1.Text = folder;
            status.Text = "Found DDLC. Press Next.";
            mf.SetButtonsEnabled(true, true);
        }

        private void button1_Click(object sender, EventArgs e)
        {
            using OpenFileDialog dialog = new()
            {
                Title = "Choose the DDLC zip, or DDLC.exe in the game folder",
                Filter = "DDLC zip or program|*.zip;DDLC.exe;*.rpa",
            };
            if (dialog.ShowDialog() != DialogResult.OK)
                return;
            string picked = dialog.FileName;
            string? folder = picked.EndsWith(".zip", StringComparison.OrdinalIgnoreCase)
                ? DdlcFinder.FromZip(picked)
                : Path.GetDirectoryName(picked.EndsWith(".rpa", StringComparison.OrdinalIgnoreCase) ? Path.GetDirectoryName(picked)! : picked);
            if (folder != null && DdlcFinder.IsGame(folder))
                Use(folder);
            else
                MessageBox.Show("That is not a complete copy of DDLC. Choose the zip from ddlc.moe, or DDLC.exe in the unpacked game.", "DDLC not found", MessageBoxButtons.OK, MessageBoxIcon.Information);
        }
    }
}
