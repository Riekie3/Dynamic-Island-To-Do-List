// parity <data folder> <output file>: the answers of normal .NET.
var lines = await TaskIsland.Parity.Questions.RunAsync(args[0]);
File.WriteAllLines(args[1], lines);
Console.WriteLine($"{lines.Count} answers");
