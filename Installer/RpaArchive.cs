using System.IO.Compression;
using System.Text;

namespace Installer
{
    /// <summary>
    /// Reads Ren'Py archives (RPA-3.0). The index is a zlib-compressed Python pickle; only the
    /// few instructions such an index is made of are understood, and nothing in it is ever run.
    /// </summary>
    internal static class RpaArchive
    {
        /// <summary>
        /// Writes the files of <paramref name="archive"/> that are in one of
        /// <paramref name="folders"/> below <paramref name="destination"/>.
        /// </summary>
        public static void Extract(string archive, string destination, IReadOnlyCollection<string> folders)
        {
            // A cut-off or broken archive shows up in many ways; all of them are bad data.
            try { Unpack(archive, destination, folders); }
            catch (Exception e) when (e is EndOfStreamException or FormatException or InvalidCastException
                or KeyNotFoundException or ArgumentException or OverflowException)
            {
                throw new InvalidDataException($"{Path.GetFileName(archive)} is damaged.", e);
            }
        }

        private static void Unpack(string archive, string destination, IReadOnlyCollection<string> folders)
        {
            using FileStream file = File.OpenRead(archive);
            byte[] header = new byte[34];
            file.ReadExactly(header);
            string[] parts = Encoding.ASCII.GetString(header).Split([' ', '\n'], StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length < 3 || parts[0] != "RPA-3.0")
                throw new InvalidDataException($"{Path.GetFileName(archive)} is not an RPA-3.0 archive.");
            file.Position = Convert.ToInt64(parts[1], 16);
            long key = Convert.ToInt64(parts[2], 16);
            using MemoryStream index = new();
            using (ZLibStream zlib = new(file, CompressionMode.Decompress, leaveOpen: true))
                zlib.CopyTo(index);

            string root = Path.GetFullPath(destination) + Path.DirectorySeparatorChar;
            foreach (var (name, value) in (Dictionary<object, object>)Unpickle(index.ToArray()))
            {
                string path = (string)name;
                if (!folders.Contains(path.Split('/')[0]))
                    continue;
                string target = Path.GetFullPath(Path.Combine(root, path));
                // A name must not lead out of the destination.
                if (!target.StartsWith(root, StringComparison.OrdinalIgnoreCase))
                    throw new InvalidDataException("The archive holds a file with an unsafe name.");
                Directory.CreateDirectory(Path.GetDirectoryName(target)!);
                using FileStream output = File.Create(target);
                foreach (object[] piece in ((List<object>)value).Cast<object[]>())
                {
                    long offset = (long)piece[0] ^ key;
                    long length = (long)piece[1] ^ key;
                    byte[] prefix = piece.Length > 2 && piece[2] is string text ? Encoding.Latin1.GetBytes(text) : [];
                    output.Write(prefix);
                    byte[] data = new byte[length - prefix.Length];
                    file.Position = offset;
                    file.ReadExactly(data);
                    output.Write(data);
                }
            }
        }

        private static object Unpickle(byte[] data)
        {
            BinaryReader r = new(new MemoryStream(data));
            List<object> stack = [];
            Stack<int> marks = new();
            Dictionary<long, object> memo = [];
            object Pop() { object top = stack[^1]; stack.RemoveAt(stack.Count - 1); return top; }
            List<object> PopMark()
            {
                int mark = marks.Pop();
                List<object> items = stack.GetRange(mark, stack.Count - mark);
                stack.RemoveRange(mark, stack.Count - mark);
                return items;
            }
            string Text(int length, Encoding encoding) => encoding.GetString(r.ReadBytes(length));
            string Line()
            {
                StringBuilder line = new();
                for (char c; (c = (char)r.ReadByte()) != '\n';) line.Append(c);
                return line.ToString();
            }
            while (true)
            {
                byte op = r.ReadByte();
                switch ((char)op)
                {
                    case '\x80': r.ReadByte(); break; // protocol
                    case '\x95': r.ReadInt64(); break; // frame
                    case '}': stack.Add(new Dictionary<object, object>()); break;
                    case ']': stack.Add(new List<object>()); break;
                    case '(': marks.Push(stack.Count); break;
                    case 'J': stack.Add((long)r.ReadInt32()); break;
                    case 'K': stack.Add((long)r.ReadByte()); break;
                    case 'M': stack.Add((long)r.ReadUInt16()); break;
                    case '\x8a': // a long of any size
                        {
                            byte[] bytes = r.ReadBytes(r.ReadByte());
                            stack.Add((long)new System.Numerics.BigInteger(bytes));
                            break;
                        }
                    case 'X': stack.Add(Text(r.ReadInt32(), Encoding.UTF8)); break;
                    case '\x8c': stack.Add(Text(r.ReadByte(), Encoding.UTF8)); break;
                    case 'U': case 'C': stack.Add(Text(r.ReadByte(), Encoding.Latin1)); break;
                    case 'T': case 'B': stack.Add(Text(r.ReadInt32(), Encoding.Latin1)); break;
                    case 'q': memo[r.ReadByte()] = stack[^1]; break;
                    case 'r': memo[r.ReadUInt32()] = stack[^1]; break;
                    case '\x94': memo[memo.Count] = stack[^1]; break;
                    case 'h': stack.Add(memo[r.ReadByte()]); break;
                    case 'j': stack.Add(memo[r.ReadUInt32()]); break;
                    case '\x85': stack.Add(new[] { Pop() }); break;
                    case '\x86': { object b = Pop(), a = Pop(); stack.Add(new[] { a, b }); break; }
                    case '\x87': { object c = Pop(), b = Pop(), a = Pop(); stack.Add(new[] { a, b, c }); break; }
                    case 't': stack.Add(PopMark().ToArray()); break;
                    case ')': stack.Add(Array.Empty<object>()); break;
                    case 'a': { object item = Pop(); ((List<object>)stack[^1]).Add(item); break; }
                    case 'e': { var items = PopMark(); ((List<object>)stack[^1]).AddRange(items); break; }
                    case 's': { object v = Pop(), k = Pop(); ((Dictionary<object, object>)stack[^1])[k] = v; break; }
                    case 'u':
                        {
                            var items = PopMark();
                            var map = (Dictionary<object, object>)stack[^1];
                            for (int i = 0; i < items.Count; i += 2) map[items[i]] = items[i + 1];
                            break;
                        }
                    // Python 3 writes an empty prefix as a call to bytes(). It is not called.
                    case 'c': Line(); stack.Add(Line()); break;
                    case 'R': Pop(); Pop(); stack.Add(""); break;
                    case '.': return Pop();
                    default: throw new InvalidDataException($"The archive's index has an unknown entry (0x{op:x2}).");
                }
            }
        }
    }
}
