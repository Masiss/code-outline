import com.sun.source.util.JavacTask;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

/** Independent Java syntax oracle: parse-only (no enter/attr/flow). */
public final class java_parse_oracle {
    public static void main(String[] args) throws IOException {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        if (compiler == null) {
            System.err.println("no system java compiler");
            System.exit(2);
        }
        try (StandardJavaFileManager files =
                compiler.getStandardFileManager(null, null, StandardCharsets.UTF_8)) {
            int failed = 0;
            for (String arg : args) {
                Path path = Path.of(arg);
                DiagnosticCollector<JavaFileObject> diagnostics = new DiagnosticCollector<>();
                Iterable<? extends JavaFileObject> units =
                        files.getJavaFileObjectsFromPaths(List.of(path));
                JavacTask task = (JavacTask) compiler.getTask(
                        null, files, diagnostics, List.of("-proc:none"), null, units);
                try {
                    task.parse();
                } catch (IOException error) {
                    System.err.println(arg + ": io error: " + error);
                    failed++;
                    continue;
                }
                List<Diagnostic<? extends JavaFileObject>> errors = new ArrayList<>();
                for (Diagnostic<? extends JavaFileObject> d : diagnostics.getDiagnostics()) {
                    if (d.getKind() == Diagnostic.Kind.ERROR) {
                        errors.add(d);
                    }
                }
                if (errors.isEmpty()) {
                    System.out.println("OK " + arg);
                } else {
                    failed++;
                    System.out.println("FAIL " + arg);
                    for (Diagnostic<? extends JavaFileObject> d : errors) {
                        System.out.println("  " + d.getLineNumber() + ":" + d.getColumnNumber()
                                + " " + d.getMessage(null));
                    }
                }
            }
            System.exit(failed == 0 ? 0 : 1);
        }
    }
}
