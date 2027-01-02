using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Data;
using System.Drawing;
using System.Text;
using System.Windows.Forms;
using System.IO;
using System.Diagnostics;

namespace Installer
{
    public partial class FinishedPage : UserControl, IWizardPage
    {
        /// <summary>The AfterDesk Discord server (the app's DISCORD_INVITE in services/mod.rs).</summary>
        private const string DiscordInvite = "https://discord.gg/9fGzjwsUR7";

        private InstallerContext ctx;

        public string Title => "Finished";
        public string Description => "AfterDesk has successfully been installed onto your system.";
        public ButtonLayout ButtonLayout => ButtonLayout.Finish;

        public bool CanButtonRight() => true;
        public bool CanButtonLeft() => false;
        public void OnEnterPage() { }
        public void OnLeavePage()
        {
            if (startAfterDesk.Checked)
            {
                StartAfterDesk();
            }
        }

        public FinishedPage(InstallerContext ctx)
        {
            this.ctx = ctx;
            InitializeComponent();
            Label next = new() { Location = new Point(13, 66), Size = new Size(406, 34), Text = "On first start, AfterDesk helps you get a free model key. You can skip it." };
            LinkLabel key = new() { Location = new Point(13, 100), AutoSize = true, Text = "Get a free OpenRouter key now" };
            key.LinkClicked += (_, _) =>
            {
                try { Elevation.OpenUrlUnelevated("https://openrouter.ai/keys"); }
                catch (Exception) { MessageBox.Show("Open https://openrouter.ai/keys in your browser.", "Model key"); }
            };
            panel1.Controls.Add(next);
            panel1.Controls.Add(key);
            linkLabel1.Text = DiscordInvite.Replace("https://", "");
            linkLabel1.LinkClicked += (_, _) => OpenDiscord();
        }

        private static void OpenDiscord()
        {
            try
            {
                Elevation.OpenUrlUnelevated(DiscordInvite);
            }
            catch (Exception)
            {
                MessageBox.Show($"Failed to open web browser. Please visit {DiscordInvite} manually.", "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }

        private void StartAfterDesk()
        {
            try
            {
                // Never as administrator, even if the installer is.
                Elevation.StartUnelevated(Path.Combine(ctx.installPath, "AfterDesk.exe"), ctx.installPath);
            }
            catch (Exception ex)
            {
                MessageBox.Show("Failed to start AfterDesk: " + ex.Message, "Error", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }
    }
}
